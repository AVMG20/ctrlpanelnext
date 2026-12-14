mod support;

use app::billing::ledger::{self, Entry};
use app::billing::{self, Credits};
use app::models::{Allocation, GameTemplate, Server, ServerStatus, Setting, SuspensionReason, TransactionKind, User};
use app::runtime::{
    self, DestroyServer, InstallServer, PowerAction, PowerServer, PowerState, RuntimeError, allocations, console, spec,
};
use app::settings;
use laravel::model::update;
use laravel::queue;
use laravel::testing::prelude::*;
use support::FakeDocker;

async fn installed(app: &Application) -> laravel::Result<(Server, std::sync::Arc<FakeDocker>)> {
    support::scratch_storage().await?;
    let docker = FakeDocker::install(app);
    let server = support::installable_server().await?;

    app.job(InstallServer {
        server: server.clone(),
        wipe: false,
    })
    .await
    .assert_succeeded();

    Ok((Server::find_or_fail(server.id).await?, docker))
}

#[laravel::test]
async fn installing_pulls_the_image_and_creates_and_starts_the_container(app: Application) -> laravel::Result<()> {
    let (server, docker) = installed(&app).await?;
    let name = spec::container_name(&server);

    assert_eq!(server.status, ServerStatus::Active);
    assert_eq!(server.container_id.as_deref(), Some(format!("id-{name}").as_str()));
    assert_eq!(server.install_error, None);
    assert_eq!(*docker.pulled.lock().unwrap(), ["itzg/minecraft-server:latest"]);
    assert!(docker.container(&name).is_some_and(|container| container.running));
    assert_eq!(docker.networks.lock().unwrap()[0].name, "ctrlpanel");

    let ports = allocations::of(&server).await?;
    assert_eq!(ports.len(), 1);
    assert!(ports[0].is_primary);

    let settings = Setting::get::<settings::Docker>().await?;
    assert!(runtime::data_dir(&settings, &server).is_dir());

    let progress = console::install_history(&server).await?;
    assert!(progress.iter().any(|line| line.contains("Pull complete")));

    Ok(())
}

#[laravel::test]
async fn an_install_that_cannot_succeed_is_marked_failed_with_the_reason(app: Application) -> laravel::Result<()> {
    support::scratch_storage().await?;
    let docker = FakeDocker::install(&app);
    let mut server = support::installable_server().await?;
    update!(server {
        image: "someone/cryptominer:latest"
    })
    .await?;

    app.job(InstallServer {
        server: server.clone(),
        wipe: false,
    })
    .await
    .assert_succeeded();

    let server = Server::find_or_fail(server.id).await?;
    assert_eq!(server.status, ServerStatus::InstallFailed);
    assert!(
        server
            .install_error
            .unwrap_or_default()
            .contains("isn't one of the template's images")
    );
    assert!(docker.pulled.lock().unwrap().is_empty());
    assert!(docker.containers.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test]
async fn an_offline_node_fails_the_attempt_so_it_is_retried(app: Application) -> laravel::Result<()> {
    support::scratch_storage().await?;
    let docker = FakeDocker::install(&app);
    docker.go_offline();
    let server = support::installable_server().await?;

    app.job(InstallServer {
        server: server.clone(),
        wipe: false,
    })
    .await
    .assert_failed_with::<RuntimeError>();

    let server = Server::find_or_fail(server.id).await?;
    assert_eq!(server.status, ServerStatus::Installing);
    assert!(
        console::install_history(&server)
            .await?
            .iter()
            .any(|line| line.contains("offline"))
    );

    Ok(())
}

#[laravel::test]
async fn status_reads_live_state_and_survives_an_offline_node(app: Application) -> laravel::Result<()> {
    let (server, docker) = installed(&app).await?;

    let state = runtime::status(&server).await?;
    assert_eq!(state.state, PowerState::Running);
    assert_eq!(state.cpu_percent, 42.0);
    assert_eq!(state.memory_bytes, 512 * 1024 * 1024);
    assert_eq!(state.memory_limit_bytes, 2048 * 1024 * 1024);
    assert!(state.uptime_seconds.is_some());

    docker.go_offline();
    assert_eq!(runtime::status(&server).await?.state, PowerState::NodeOffline);

    Ok(())
}

#[laravel::test]
async fn power_actions_are_queued(app: Application) -> laravel::Result<()> {
    let (server, _docker) = installed(&app).await?;
    let queue = queue::fake();

    runtime::power(&server, PowerAction::Restart).await?;

    queue.assert_pushed_where::<PowerServer>(|job| job.server.id == server.id && job.action == PowerAction::Restart);

    Ok(())
}

#[laravel::test]
async fn suspended_servers_refuse_to_start(app: Application) -> laravel::Result<()> {
    let (mut server, docker) = installed(&app).await?;
    *docker.stop_on.lock().unwrap() = Some("stop".into());

    billing::suspend(&mut server, SuspensionReason::Admin).await?;

    assert_eq!(server.status, ServerStatus::Suspended);
    assert!(server.suspended_at.is_some());
    assert!(!docker.container(&spec::container_name(&server)).unwrap().running);

    let queue = queue::fake();
    let error = runtime::power(&server, PowerAction::Start)
        .await
        .expect_err("suspended servers can't start");
    assert!(matches!(
        error.downcast_ref::<RuntimeError>(),
        Some(RuntimeError::Suspended)
    ));
    assert!(runtime::send_command(&server, "say hi").await.is_err());
    queue.assert_nothing_pushed();

    app.job(PowerServer {
        server: server.clone(),
        action: PowerAction::Start,
    })
    .await
    .assert_succeeded();
    assert!(!docker.container(&spec::container_name(&server)).unwrap().running);

    let owner = User::find_or_fail(server.user_id).await?;
    ledger::record(
        &owner,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(1), "Deposit"),
    )
    .await?;
    billing::unsuspend(&mut server).await?;
    assert_eq!(server.status, ServerStatus::Active);
    assert!(server.suspended_at.is_none());

    Ok(())
}

#[laravel::test]
async fn stopping_sends_the_stop_command_and_waits(app: Application) -> laravel::Result<()> {
    let (server, docker) = installed(&app).await?;
    *docker.stop_on.lock().unwrap() = Some("stop".into());

    app.job(PowerServer {
        server: server.clone(),
        action: PowerAction::Stop,
    })
    .await
    .assert_succeeded();

    let name = spec::container_name(&server);
    assert_eq!(*docker.stdin.lock().unwrap(), [(name.clone(), "stop".to_owned())]);
    assert!(docker.kills.lock().unwrap().is_empty());
    assert!(!docker.container(&name).unwrap().running);

    Ok(())
}

#[laravel::test]
async fn a_game_that_ignores_its_stop_command_is_killed(app: Application) -> laravel::Result<()> {
    let (server, docker) = installed(&app).await?;
    let mut settings = Setting::get::<settings::Docker>().await?;
    settings.stop_timeout_seconds = 1;
    Setting::put(&settings).await?;

    app.job(PowerServer {
        server: server.clone(),
        action: PowerAction::Stop,
    })
    .await
    .assert_succeeded();

    assert_eq!(*docker.kills.lock().unwrap(), [spec::container_name(&server)]);

    Ok(())
}

#[laravel::test]
async fn templates_without_a_stop_command_are_stopped_with_sigterm(app: Application) -> laravel::Result<()> {
    let (server, docker) = installed(&app).await?;
    let mut template = GameTemplate::find_or_fail(server.game_template_id).await?;
    update!(template { stop_command: "" }).await?;

    app.job(PowerServer {
        server: server.clone(),
        action: PowerAction::Stop,
    })
    .await
    .assert_succeeded();

    assert_eq!(*docker.stops.lock().unwrap(), [spec::container_name(&server)]);
    assert!(docker.stdin.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test]
async fn starting_recreates_a_missing_container(app: Application) -> laravel::Result<()> {
    let (server, docker) = installed(&app).await?;
    let name = spec::container_name(&server);
    docker.containers.lock().unwrap().clear();

    app.job(PowerServer {
        server: server.clone(),
        action: PowerAction::Start,
    })
    .await
    .assert_succeeded();

    assert!(docker.container(&name).is_some_and(|container| container.running));

    Ok(())
}

#[laravel::test]
async fn servers_over_their_disk_limit_cannot_start(app: Application) -> laravel::Result<()> {
    let (mut server, _docker) = installed(&app).await?;
    let mut limits = server.limits;
    limits.disk_mb = 1;
    update!(server { limits: limits }).await?;

    let settings = Setting::get::<settings::Docker>().await?;
    std::fs::write(
        runtime::data_dir(&settings, &server).join("world.dat"),
        vec![0_u8; 2 * 1024 * 1024],
    )?;

    let error = runtime::power(&server, PowerAction::Start)
        .await
        .expect_err("over the disk limit");
    assert!(matches!(
        error.downcast_ref::<RuntimeError>(),
        Some(RuntimeError::OverDiskLimit)
    ));

    Ok(())
}

#[laravel::test]
async fn destroying_removes_the_container_files_and_ports(app: Application) -> laravel::Result<()> {
    let (server, docker) = installed(&app).await?;
    let settings = Setting::get::<settings::Docker>().await?;
    let data_dir = runtime::data_dir(&settings, &server);
    std::fs::write(data_dir.join("server.properties"), "motd=hi")?;

    app.job(DestroyServer { server: server.clone() })
        .await
        .assert_succeeded();

    assert!(docker.container(&spec::container_name(&server)).is_none());
    assert!(!data_dir.exists());
    assert!(Server::find(server.id).await?.is_none());
    let held = Allocation::query()
        .filter(Allocation::server_id.is_not_null())
        .count()
        .await?;
    assert_eq!(held, 0);

    Ok(())
}

#[laravel::test]
async fn commands_go_to_stdin_or_the_templates_console_program(app: Application) -> laravel::Result<()> {
    let (server, docker) = installed(&app).await?;
    let name = spec::container_name(&server);

    runtime::send_command(&server, "say hello").await?;
    assert_eq!(*docker.stdin.lock().unwrap(), [(name.clone(), "say hello".to_owned())]);

    let mut template = GameTemplate::find_or_fail(server.game_template_id).await?;
    update!(template { console_exec: "inject" }).await?;

    runtime::send_command(&server, "say $(id)").await?;
    assert_eq!(
        *docker.execs.lock().unwrap(),
        [(name, vec!["inject".to_owned(), "say $(id)".to_owned()])]
    );

    let error = runtime::send_command(&server, "say hi\nop me")
        .await
        .expect_err("line breaks are refused");
    assert!(matches!(
        error.downcast_ref::<RuntimeError>(),
        Some(RuntimeError::InvalidCommand)
    ));

    Ok(())
}
