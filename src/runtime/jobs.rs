//! The queued jobs behind the lifecycle functions in `runtime`. Each job reloads its server, so it
//! acts on current state, and treats an unreachable Docker daemon as worth retrying.

use std::path::Path;
use std::time::Duration;

use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};

use crate::models::{Backup, GameTemplate, Server, ServerStatus};
use crate::runtime::{self, Docker, PowerAction, RuntimeError, allocations, backups, console, disk, spec};
use crate::settings;

/// Installs or reinstalls a server: ports, data directory, network, image, and container, then
/// starts it. `wipe` deletes the server's files first.
#[derive(Queueable)]
pub struct InstallServer {
    pub server: Server,
    #[serde(default)]
    pub wipe: bool,
}

#[job(name = "runtime.install", tries = 3, backoff = [30.seconds(), 2.minutes()], timeout = 30.minutes())]
impl InstallServer {
    async fn handle(self, docker: Inject<dyn Docker>) -> laravel::Result<()> {
        let mut server = self.server;

        match install(&mut server, self.wipe, &*docker).await {
            Ok(()) => Ok(()),
            Err(error) if runtime::is_offline(&error) => {
                console::record_install(&server, "The node is offline; the install will be retried.").await?;
                Err(error)
            }
            Err(error) => mark_failed(&mut server, &error).await,
        }
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        let mut server = self.server;

        mark_failed(&mut server, error).await
    }
}

/// Starts, stops, restarts, or kills a server's container.
#[derive(Queueable)]
pub struct PowerServer {
    pub server: Server,
    pub action: PowerAction,
}

#[job(name = "runtime.power", timeout = 5.minutes())]
impl PowerServer {
    async fn handle(self, docker: Inject<dyn Docker>) -> laravel::Result<()> {
        let server = self.server;

        match self.action {
            PowerAction::Start => start(&server, &*docker).await,
            PowerAction::Stop => stop(&server, &*docker).await,
            PowerAction::Restart => {
                stop(&server, &*docker).await?;
                start(&server, &*docker).await
            }
            PowerAction::Kill => docker.kill_container(&spec::container_name(&server)).await,
        }
    }
}

/// Removes a server's container, files, backups, and ports, then its record. A server billing
/// ended (cancelled or terminated) keeps its record for the billing history.
#[derive(Queueable)]
pub struct DestroyServer {
    pub server: Server,
}

#[job(name = "runtime.destroy", tries = 5, backoff = 1.minutes(), timeout = 10.minutes())]
impl DestroyServer {
    async fn handle(self, docker: Inject<dyn Docker>) -> laravel::Result<()> {
        let mut server = self.server;
        let settings = runtime::docker_settings().await?;

        docker.remove_container(&spec::container_name(&server)).await?;

        remove_dir(runtime::data_dir(&settings, &server)).await?;
        remove_dir(backups::directory(&settings, &server)).await?;
        allocations::release(&server).await?;

        if matches!(server.status, ServerStatus::Cancelled | ServerStatus::Terminated) {
            Backup::query().filter(Backup::server_id.eq(server.id)).delete().await?;
            update!(server {
                container_id: None::<String>
            })
            .await?;
        } else {
            server.delete().await?;
        }

        Ok(())
    }
}

async fn install(server: &mut Server, wipe: bool, docker: &dyn Docker) -> laravel::Result<()> {
    if server.status != ServerStatus::Installing {
        update!(server {
            status: ServerStatus::Installing,
            install_error: None::<String>,
        })
        .await?;
    }

    console::clear_install(server).await?;
    console::record_install(server, "Preparing the server…").await?;

    docker.ping().await?;

    let settings = runtime::docker_settings().await?;
    let template = GameTemplate::find_or_fail(server.game_template_id).await?;
    let ports = allocations::assign(server, server.limits.port_limit).await?;
    let data_dir = runtime::data_dir(&settings, server);
    let config = spec::container(server, &template, &ports, &settings, &data_dir)?;
    let name = spec::container_name(server);

    docker.remove_container(&name).await?;
    prepare_data_dir(&data_dir, &settings, wipe).await?;
    docker.ensure_network(spec::network(&settings)).await?;

    console::record_install(server, &format!("Pulling {}…", server.image)).await?;
    let (lines, mut progress) = tokio::sync::mpsc::unbounded_channel();
    let image = server.image.clone();
    let pull = async move {
        let report = move |line| {
            lines.send(line).ok();
        };
        docker.pull_image(&image, &report).await
    };
    let record = async {
        while let Some(line) = progress.recv().await {
            console::record_install(server, &line).await.ok();
        }
    };
    let (pulled, ()) = tokio::join!(pull, record);
    pulled?;

    let container_id = docker.create_container(&name, config).await?;
    runtime::applied_startup(server).await?;

    update!(server {
        status: ServerStatus::Active,
        container_id: Some(container_id),
        install_error: None::<String>,
    })
    .await?;

    console::record_install(server, "Installed. Starting the server…").await?;

    if let Err(error) = docker.start_container(&name).await {
        console::record_install(server, &format!("The server couldn't start: {error}")).await?;
    }

    Ok(())
}

/// Starts the container, recreating it first from the server's current snapshot so changed
/// startup settings, images, and ports apply (Wings does the same on every boot). Quietly does
/// nothing for servers that may not start.
pub(crate) async fn start(server: &Server, docker: &dyn Docker) -> laravel::Result<()> {
    if server.status != ServerStatus::Active || disk::is_over_limit(server).await? {
        tracing::info!(server = %server.uuid, status = ?server.status, "skipped starting a server that may not start");
        return Ok(());
    }

    let name = spec::container_name(server);

    if docker.inspect_container(&name).await?.is_some_and(|info| info.running) {
        return Ok(());
    }

    let settings = runtime::docker_settings().await?;
    let template = GameTemplate::find_or_fail(server.game_template_id).await?;
    let ports = allocations::of(server).await?;
    let config = spec::container(
        server,
        &template,
        &ports,
        &settings,
        &runtime::data_dir(&settings, server),
    )?;

    docker.ensure_network(spec::network(&settings)).await?;
    docker.remove_container(&name).await?;

    let container_id = match docker.create_container(&name, config.clone()).await {
        Err(error) if runtime::docker::is_not_found(&error) => {
            // A newly chosen image isn't on this host yet...
            docker.pull_image(&server.image, &|_| {}).await?;
            docker.create_container(&name, config).await?
        }
        created => created?,
    };

    update!(Server::query().filter(Server::id.eq(server.id)) {
        container_id: Some(container_id),
    })
    .await?;
    runtime::applied_startup(server).await?;

    docker.start_container(&name).await
}

/// Stops gracefully: the template's stop command (or `SIGTERM` when it has none), then a kill
/// once the stop timeout passes.
pub(crate) async fn stop(server: &Server, docker: &dyn Docker) -> laravel::Result<()> {
    let name = spec::container_name(server);

    if !docker.inspect_container(&name).await?.is_some_and(|info| info.running) {
        return Ok(());
    }

    let settings = runtime::docker_settings().await?;
    let template = GameTemplate::find_or_fail(server.game_template_id).await?;
    let timeout = Duration::from_secs(settings.stop_timeout_seconds.into());

    if template.stop_command.trim().is_empty() {
        return docker.stop_container(&name, timeout).await;
    }

    let sent = match &template.console_exec {
        Some(program) if !program.trim().is_empty() => {
            docker
                .exec(&name, vec![program.trim().to_owned(), template.stop_command.clone()])
                .await
        }
        _ => docker.write_stdin(&name, &template.stop_command).await,
    };

    if sent.is_ok() && stopped_within(docker, &name, timeout).await? {
        return Ok(());
    }

    docker.kill_container(&name).await
}

async fn stopped_within(docker: &dyn Docker, name: &str, timeout: Duration) -> laravel::Result<bool> {
    let deadline = tokio::time::Instant::now() + timeout;

    loop {
        if !docker.inspect_container(name).await?.is_some_and(|info| info.running) {
            return Ok(true);
        }

        if tokio::time::Instant::now() >= deadline {
            return Ok(false);
        }

        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Creates the server's data directory (emptied first when `wipe`) and gives it to the runtime
/// user. When the panel can't change ownership (it isn't root and the directory isn't already
/// owned by that user), it logs why: the fix is running the panel as the runtime user.
pub(crate) async fn prepare_data_dir(path: &Path, settings: &settings::Docker, wipe: bool) -> laravel::Result<()> {
    let path = path.to_owned();
    let (uid, gid) = (settings.runtime_uid, settings.runtime_gid);

    laravel::task::spawn_blocking(move || -> laravel::Result<()> {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};

        if wipe && path.exists() {
            std::fs::remove_dir_all(&path)?;
        }

        std::fs::create_dir_all(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o750))?;

        if let Err(error) = std::os::unix::fs::chown(&path, Some(uid), Some(gid))
            && std::fs::metadata(&path)?.uid() != uid
        {
            tracing::warn!(
                %error,
                path = %path.display(),
                uid,
                "couldn't give a server's data directory to the runtime user; run the panel as that user"
            );
        }

        Ok(())
    })
    .await?
}

async fn remove_dir(path: std::path::PathBuf) -> laravel::Result<()> {
    match tokio::fs::remove_dir_all(&path).await {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

async fn mark_failed(server: &mut Server, error: &laravel::Error) -> laravel::Result<()> {
    let reason = match error.downcast_ref::<RuntimeError>() {
        Some(error) => error.to_string(),
        None => format!("The install failed: {error}"),
    };

    tracing::warn!(server = %server.uuid, %error, "a server install failed");

    console::record_install(server, &reason).await?;

    update!(server {
        status: ServerStatus::InstallFailed,
        install_error: Some(reason),
    })
    .await?;

    Ok(())
}
