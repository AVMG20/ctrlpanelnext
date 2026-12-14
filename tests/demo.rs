mod support;

use std::collections::BTreeMap;
use std::time::Duration;

use app::billing::ledger;
use app::models::{
    Allocation, CreditTransaction, GameTemplate, Product, Server, ServerStat, ServerStatus, Setting, User,
};
use app::runtime::{self, Docker, InstallServer, PowerAction, PowerServer, PowerState, console, spec};
use app::seeders;
use app::settings::{self, Branding};
use futures::StreamExt;
use laravel::auth::ResetPasswordEmail;
use laravel::db::Json;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn demo_app() -> Application {
    app::testing::configure().with_env("APP_DEMO", "true").create()
}

/// A server on its own template, ready to install on the simulated engine.
async fn server_on(image: &str, ready_pattern: &str, stop_command: &str) -> laravel::Result<Server> {
    support::scratch_storage().await?;
    let template = create!(GameTemplate::factory() {
        docker_image: image,
        stop_command: stop_command,
        ready_pattern: Some(ready_pattern),
        port_env: "SERVER_PORT",
        container_port: 25565_u16,
        data_path: "/data",
    })
    .await?;
    let server = create!(Server::factory() {
        game_template: &template,
        image: image,
        environment: Json(BTreeMap::from([("SERVER_PORT".to_owned(), "25600".to_owned())])),
    })
    .await?;
    Allocation::factory().count(2).create().await?;

    Ok(server)
}

async fn install(app: &Application, server: &Server) -> laravel::Result<Server> {
    app.job(InstallServer {
        server: server.clone(),
        wipe: false,
    })
    .await
    .assert_succeeded();

    Server::find_or_fail(server.id).await
}

async fn is_running(server: &Server) -> laravel::Result<bool> {
    let docker = laravel::resolve::<dyn Docker>().await?;

    Ok(docker
        .inspect_container(&spec::container_name(server))
        .await?
        .is_some_and(|info| info.running))
}

#[laravel::test(app = demo_app)]
async fn the_simulated_engine_installs_boots_and_stops_a_server(app: Application) -> laravel::Result<()> {
    let server = server_on(
        "itzg/minecraft-server:latest",
        r#"Done \([0-9.]+s\)! For help, type "help""#,
        "stop",
    )
    .await?;
    let server = install(&app, &server).await?;

    assert_eq!(server.status, ServerStatus::Active);
    let progress = console::install_history(&server).await?;
    assert!(progress.iter().any(|line| line.ends_with("Pull complete")));
    let data = runtime::data_dir(&Setting::get::<settings::Docker>().await?, &server);
    assert!(data.join("server.properties").is_file());
    assert!(data.join("world/region/r.0.0.mca").is_file());
    assert!(data.join("plugins").is_dir());
    assert_eq!(runtime::status(&server).await?.state, PowerState::Starting);

    app.travel(1.minutes());
    let state = runtime::status(&server).await?;
    assert_eq!(state.state, PowerState::Running);
    assert!(state.cpu_percent > 0.0 && state.cpu_percent <= 100.0);
    assert!(state.memory_bytes > 0 && state.memory_bytes <= state.memory_limit_bytes);

    runtime::send_command(&server, "list").await?;
    app.travel(1.seconds());
    let output = console::history(&server).await?;
    assert!(output.iter().any(|line| line.contains("Done (")));
    assert!(
        output
            .iter()
            .any(|line| line.contains("There are 0 of a max of 20 players online"))
    );

    app.travel_back();
    app.job(PowerServer {
        server: server.clone(),
        action: PowerAction::Stop,
    })
    .await
    .assert_succeeded();
    let state = runtime::status(&server).await?;
    assert_eq!(state.state, PowerState::Stopped);
    assert_eq!(state.exit_code, Some(0));

    Ok(())
}

#[laravel::test(app = demo_app)]
async fn a_server_whose_container_is_gone_starts_again_and_can_be_killed(app: Application) -> laravel::Result<()> {
    let server = server_on("lloesche/valheim-server:latest", "Game server connected", "").await?;
    let server = install(&app, &server).await?;
    let docker = laravel::resolve::<dyn Docker>().await?;
    let name = spec::container_name(&server);

    docker.remove_container(&name).await?;
    assert_eq!(runtime::status(&server).await?.state, PowerState::Stopped);

    app.job(PowerServer {
        server: server.clone(),
        action: PowerAction::Start,
    })
    .await
    .assert_succeeded();
    assert!(is_running(&server).await?);

    app.job(PowerServer {
        server: server.clone(),
        action: PowerAction::Kill,
    })
    .await
    .assert_succeeded();
    let state = runtime::status(&server).await?;
    assert_eq!(state.state, PowerState::Stopped);
    assert_eq!(state.exit_code, Some(137));

    Ok(())
}

#[laravel::test(app = demo_app)]
async fn the_simulated_log_streams_the_boot_up_to_the_templates_ready_line(app: Application) -> laravel::Result<()> {
    let server = server_on("ghcr.io/example/custom-game:1.0", "Ready to play", "").await?;
    let server = install(&app, &server).await?;
    let docker = laravel::resolve::<dyn Docker>().await?;
    let name = spec::container_name(&server);
    let info = docker.inspect_container(&name).await?.expect("container");
    let since = info
        .started_at
        .as_deref()
        .expect("started")
        .parse::<Timestamp>()?
        .as_second();

    let mut lines = docker.follow_logs(&name, Some(since)).await?;
    let mut seen = Vec::new();
    let followed = tokio::time::timeout(Duration::from_secs(20), async {
        while let Some(line) = lines.next().await {
            let line: String = line?;
            let ready = line.contains("Ready to play");
            seen.push(line);
            if ready {
                break;
            }
        }
        laravel::Result::<()>::Ok(())
    })
    .await;

    assert!(matches!(followed, Ok(Ok(()))), "the ready line never came: {seen:?}");
    assert!(
        seen.first()
            .is_some_and(|line| line.contains("Starting ghcr.io/example/custom-game:1.0"))
    );
    assert!(seen.last().is_some_and(|line| line.contains("Ready to play")));

    let mut stats = docker.stream_stats(&name).await?.expect("a stats stream");
    let usage = stats.next().await.expect("a sample")?;
    assert!(usage.cpu_percent > 0.0 && usage.memory_bytes > 0);

    Ok(())
}

#[laravel::test(app = demo_app)]
async fn the_login_page_offers_the_demo_accounts(app: Application) -> laravel::Result<()> {
    let admin = create!(User::factory() { email: "admin@example.com", is_admin: true }).await?;

    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login")
        .equals("demo", true);

    app.post("/login")
        .form([("email", "admin@example.com"), ("password", "password")])
        .await
        .assert_authenticated_as(&admin);

    Ok(())
}

#[laravel::test]
async fn outside_demo_mode_the_login_page_has_no_demo_panel(app: Application) -> laravel::Result<()> {
    app.get("/login").await.assert_inertia().equals("demo", false);

    Ok(())
}

#[laravel::test(app = demo_app)]
async fn the_demo_accounts_keep_their_email_role_and_password(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = create!(User::factory() { email: "admin@example.com", is_admin: true }).await?;
    let customer = create!(User::factory() { name: "Demo Customer", email: "demo@example.com" }).await?;
    let page = format!("/admin/users/{}", customer.id);

    app.put(&page)
        .acting_as(&admin)
        .from(&page)
        .json(json!({ "name": "Taken over", "email": "mine@example.com", "is_admin": true }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Users/Show")
        .has_flash("warning");
    let unchanged = User::find_or_fail(customer.id).await?;
    assert_eq!(
        (unchanged.name.as_str(), unchanged.email.as_str(), unchanged.is_admin),
        ("Demo Customer", "demo@example.com", false)
    );

    app.put(&page)
        .acting_as(&admin)
        .json(json!({ "name": "Renamed", "email": "demo@example.com", "is_admin": false }))
        .await
        .assert_redirect();
    assert_eq!(User::find_or_fail(customer.id).await?.name, "Renamed");

    app.post("/forgot-password")
        .from("/forgot-password")
        .form([("email", "demo@example.com")])
        .await
        .assert_redirect_back();
    assert!(mail.queued::<ResetPasswordEmail>().is_empty());
    assert_eq!(app.config().mail.default, "log");

    Ok(())
}

#[laravel::test(app = demo_app)]
async fn the_demo_seed_builds_a_lived_in_store_and_runs_again_safely(app: Application) -> laravel::Result<()> {
    support::scratch_storage().await?;

    app.seed(seeders::database).await;
    let users = User::query().count().await?;
    let servers = Server::query().count().await?;
    let transactions = CreditTransaction::query().count().await?;

    assert_eq!(users, 10);
    assert_eq!(servers, 11);
    let active = Server::query()
        .filter(Server::status.eq(ServerStatus::Active))
        .get()
        .await?;
    assert_eq!(active.len(), 11);
    for server in &active {
        assert!(is_running(server).await?, "{} isn't running", server.name);
        let minutes = ServerStat::query()
            .filter(ServerStat::server_id.eq(server.id))
            .count()
            .await?;
        assert!(minutes >= 60, "{} has {minutes} minutes of stats", server.name);
    }

    let customer = User::first_where(User::email.eq("demo@example.com"))
        .await?
        .expect("customer");
    assert_eq!(customer.servers().count().await?, 3);
    assert!(customer.created_at < laravel::now().timestamp().minus(30.days()));
    let month_ago = laravel::now().timestamp().minus(25.days());
    assert!(
        customer
            .credit_transactions()
            .filter(CreditTransaction::created_at.lt(month_ago))
            .exists()
            .await?
    );

    app.seed(seeders::database).await;
    assert_eq!(User::query().count().await?, users);
    assert_eq!(Server::query().count().await?, servers);
    assert_eq!(CreditTransaction::query().count().await?, transactions);
    for user in User::all().await? {
        assert!(ledger::is_balanced(&user).await?, "{} isn't balanced", user.email);
    }

    let admin = User::first_where(User::email.eq("admin@example.com"))
        .await?
        .expect("admin");
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("stats.servers.active", 11)
        .equals("stats.users.total", 10);

    Ok(())
}

#[laravel::test]
async fn resetting_refuses_outside_demo_mode(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.command("demo:reset").await.assert_failed();

    app.assert_model_exists(&user).await;

    Ok(())
}

#[laravel::test(app = demo_app)]
async fn resetting_puts_the_demo_back_to_its_seeded_state(app: Application) -> laravel::Result<()> {
    let scratch = support::scratch_storage().await?;
    app.seed(seeders::database).await;
    let seeded = Server::all().await?;
    let stranger = User::factory().create().await?;
    Product::first_where(Product::slug.eq("minecraft-stone"))
        .await?
        .expect("stone")
        .delete()
        .await?;
    Setting::put(&Branding {
        store_name: "Taken over".into(),
        ..Branding::default()
    })
    .await?;

    app.command("demo:reset").await.assert_successful();

    app.assert_model_missing(&stranger).await;
    for server in &seeded {
        app.assert_model_missing(server).await;
        let settings = Setting::get::<settings::Docker>().await?;
        assert!(!runtime::data_dir(&settings, server).exists());
    }
    assert!(
        Product::first_where(Product::slug.eq("minecraft-stone"))
            .await?
            .is_some()
    );
    assert_eq!(
        Setting::get::<Branding>().await?.store_name,
        Branding::default().store_name
    );
    assert!(
        Setting::get::<settings::Docker>()
            .await?
            .data_path
            .starts_with(&*scratch.to_string_lossy())
    );
    assert_eq!(User::query().count().await?, 10);
    assert_eq!(Server::query().count().await?, 11);

    Ok(())
}
