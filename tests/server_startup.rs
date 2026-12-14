mod support;

use std::collections::BTreeMap;

use app::billing::Credits;
use app::billing::pricing::{ChosenOption, Configuration};
use app::models::{
    Allocation, DockerImage, GameTemplate, OrderOption, Product, ProductOption, ProductOptionValue, Server,
    ServerStatus, TemplateVariable, User, VariableChoice,
};
use app::runtime::{self, InstallServer, PowerAction, PowerServer, spec};
use laravel::db::Json;
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::Value;
use support::FakeDocker;

struct Fixture {
    server: Server,
    owner: User,
    docker: std::sync::Arc<FakeDocker>,
}

fn variable(key: &str, label: &str, default: &str) -> TemplateVariable {
    TemplateVariable {
        key: key.into(),
        label: label.into(),
        default: default.into(),
        ..Default::default()
    }
}

fn choices(values: &[&str]) -> Vec<VariableChoice> {
    values
        .iter()
        .map(|value| VariableChoice {
            value: (*value).into(),
            label: value.to_lowercase(),
        })
        .collect()
}

/// A Minecraft-like server: an editable MOTD and difficulty, a fixed secret, and two install-time
/// options, one sold at a single price and one with a surcharge.
async fn fixture(app: &Application, version_surcharge: Credits) -> laravel::Result<Fixture> {
    support::scratch_storage().await?;
    let docker = FakeDocker::install(app);
    let order_option = Some(OrderOption {
        required: true,
        display: Default::default(),
        label: None,
        hint: None,
    });
    let template = create!(GameTemplate::factory() {
        docker_image: "itzg/minecraft-server:latest",
        docker_images: Json(vec![DockerImage { label: "Java 17".into(), image: "itzg/minecraft-server:java17".into() }]),
        startup_command: "java -jar server.jar --motd {{MOTD}} --rcon {{RCON_PASSWORD}}",
        data_path: "/data",
        variables: Json(vec![
            TemplateVariable {
                user_editable: true,
                rules: Some("required|max:59".into()),
                ..variable("MOTD", "Message of the day", "A server")
            },
            TemplateVariable {
                user_editable: true,
                rules: Some("required|in:EASY,NORMAL,HARD".into()),
                choices: choices(&["EASY", "NORMAL", "HARD"]),
                ..variable("DIFFICULTY", "Difficulty", "EASY")
            },
            TemplateVariable { secret: true, ..variable("RCON_PASSWORD", "RCON password", "hunter2") },
            TemplateVariable {
                rules: Some("required|in:PAPER,VANILLA".into()),
                choices: choices(&["PAPER", "VANILLA"]),
                order_option: order_option.clone(),
                ..variable("TYPE", "Software", "PAPER")
            },
            TemplateVariable {
                rules: Some("required|in:LATEST,1.20.4".into()),
                choices: choices(&["LATEST", "1.20.4"]),
                order_option,
                ..variable("VERSION", "Version", "LATEST")
            },
        ]),
    })
    .await?;
    let product = create!(Product::factory() { game_template: &template }).await?;

    let mut chosen = Vec::new();
    for (key, values, surcharge) in [
        ("TYPE", ["PAPER", "VANILLA"], Credits::from_units(0)),
        ("VERSION", ["LATEST", "1.20.4"], version_surcharge),
    ] {
        let option = create!(ProductOption::factory() { product: &product, name: key, env_key: key }).await?;
        let first = create!(ProductOptionValue::factory() {
            product_option: &option,
            label: values[0].to_lowercase(),
            value: values[0],
            is_default: true,
        })
        .await?;
        create!(ProductOptionValue::factory() {
            product_option: &option,
            label: values[1].to_lowercase(),
            value: values[1],
            price_per_month: surcharge,
            sort_order: 1,
        })
        .await?;
        chosen.push(ChosenOption {
            product_option_id: option.id,
            product_option_value_id: first.id,
            name: key.into(),
            env_key: key.into(),
            label: first.label.clone(),
            value: first.value.clone(),
            price_per_month: Credits::from_units(0),
        });
    }

    let server = create!(Server::factory().active() {
        game_template: &template,
        product: &product,
        image: "itzg/minecraft-server:latest",
        environment: Json(BTreeMap::from([
            ("MOTD".to_owned(), "A server".to_owned()),
            ("DIFFICULTY".to_owned(), "EASY".to_owned()),
            ("RCON_PASSWORD".to_owned(), "hunter2".to_owned()),
            ("TYPE".to_owned(), "PAPER".to_owned()),
            ("VERSION".to_owned(), "LATEST".to_owned()),
        ])),
        configuration: Json(Configuration { options: chosen, addons: Vec::new() }),
    })
    .await?;
    let owner = User::find_or_fail(server.user_id).await?;

    Ok(Fixture { server, owner, docker })
}

fn url(server: &Server) -> String {
    format!("/servers/{}/startup", server.uuid)
}

#[laravel::test]
async fn the_startup_tab_lists_variables_without_revealing_fixed_secrets(app: Application) -> laravel::Result<()> {
    let Fixture { server, owner, .. } = fixture(&app, Credits::from_units(0)).await?;

    let response = app.get(url(&server)).acting_as(&owner).await;

    response
        .assert_ok()
        .assert_inertia()
        .component("Server/Startup")
        .equals("variables.0.key", "MOTD")
        .equals("variables.0.editable", true)
        .equals("variables.2.key", "RCON_PASSWORD")
        .equals("variables.2.editable", false)
        .equals("variables.2.value", Value::Null)
        .equals("variables.3.key", "TYPE")
        .equals("variables.3.editable", true)
        .equals("variables.3.reinstalls", true)
        .equals("images.1.image", "itzg/minecraft-server:java17")
        .equals("startup_command", "java -jar server.jar --motd A server --rcon ••••••");

    Ok(())
}

#[laravel::test]
async fn owners_change_editable_variables_and_the_image_for_the_next_start(app: Application) -> laravel::Result<()> {
    let Fixture { server, owner, docker } = fixture(&app, Credits::from_units(0)).await?;
    let name = spec::container_name(&server);
    docker.put_running(&name);
    create!(Allocation::factory() { server_id: server.id, is_primary: true }).await?;

    app.put(url(&server))
        .acting_as(&owner)
        .json(json!({
            "environment": { "MOTD": "Welcome home", "DIFFICULTY": "HARD" },
            "image": "itzg/minecraft-server:java17",
        }))
        .await
        .assert_redirect();

    let saved = Server::find_or_fail(server.id).await?;
    assert_eq!(saved.environment["MOTD"], "Welcome home");
    assert_eq!(saved.environment["DIFFICULTY"], "HARD");
    assert_eq!(saved.image, "itzg/minecraft-server:java17");
    assert!(runtime::needs_restart(&saved).await?);

    // Starting again recreates the container from the new snapshot...
    docker.containers.lock().unwrap().get_mut(&name).unwrap().running = false;
    app.job(PowerServer {
        server: saved.clone(),
        action: PowerAction::Start,
    })
    .await
    .assert_succeeded();

    let container = docker.container(&name).unwrap();
    assert!(container.running);
    assert_eq!(container.config.image.as_deref(), Some("itzg/minecraft-server:java17"));
    assert!(container.config.env.unwrap().contains(&"MOTD=Welcome home".to_owned()));
    assert!(!runtime::needs_restart(&saved).await?);

    Ok(())
}

#[laravel::test]
async fn invalid_or_fixed_values_are_refused(app: Application) -> laravel::Result<()> {
    let Fixture { server, owner, .. } = fixture(&app, Credits::from_units(0)).await?;

    app.put(url(&server))
        .acting_as(&owner)
        .json(json!({ "environment": { "DIFFICULTY": "NIGHTMARE", "MOTD": "x".repeat(60) } }))
        .await
        .assert_invalid(&["environment.DIFFICULTY", "environment.MOTD"]);
    app.put(url(&server))
        .acting_as(&owner)
        .json(json!({ "environment": { "RCON_PASSWORD": "mine-now" } }))
        .await
        .assert_invalid(&["environment.RCON_PASSWORD"]);
    app.put(url(&server))
        .acting_as(&owner)
        .json(json!({ "environment": { "MOTD": "line\nbreak" } }))
        .await
        .assert_invalid(&["environment.MOTD"]);
    app.put(url(&server))
        .acting_as(&owner)
        .json(json!({ "image": "attacker/miner:latest" }))
        .await
        .assert_invalid(&["image"]);

    let unchanged = Server::find_or_fail(server.id).await?;
    assert_eq!(unchanged.environment, server.environment);
    assert_eq!(unchanged.image, server.image);

    Ok(())
}

#[laravel::test]
async fn an_install_option_with_one_price_changes_with_a_reinstall(app: Application) -> laravel::Result<()> {
    let Fixture { server, owner, .. } = fixture(&app, Credits::from_credits(2)).await?;
    let queue = queue::fake();

    app.put(url(&server))
        .acting_as(&owner)
        .json(json!({ "environment": { "TYPE": "VANILLA" } }))
        .await
        .assert_redirect();

    let saved = Server::find_or_fail(server.id).await?;
    assert_eq!(saved.environment["TYPE"], "VANILLA");
    assert_eq!(saved.configuration.options[0].value, "VANILLA");
    assert_eq!(saved.status, ServerStatus::Installing);
    queue.assert_pushed_where::<InstallServer>(|job| job.server.id == server.id && !job.wipe);

    // The version costs extra on one choice, so it stays as bought...
    app.put(url(&server))
        .acting_as(&owner)
        .json(json!({ "environment": { "VERSION": "1.20.4" } }))
        .await
        .assert_invalid(&["environment.VERSION"]);
    assert_eq!(Server::find_or_fail(server.id).await?.environment["VERSION"], "LATEST");

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_see_or_change_startup(app: Application) -> laravel::Result<()> {
    let Fixture { server, .. } = fixture(&app, Credits::from_units(0)).await?;
    let stranger = User::factory().create().await?;

    app.get(url(&server)).acting_as(&stranger).await.assert_not_found();
    app.put(url(&server))
        .acting_as(&stranger)
        .json(json!({ "environment": { "MOTD": "pwned" } }))
        .await
        .assert_not_found();

    Ok(())
}
