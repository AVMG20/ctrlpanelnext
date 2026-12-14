//! The Docker game server runtime: provisioning containers from game templates on this host,
//! power actions, console and log streaming, resource stats, files, and backups.
//!
//! The runtime owns container state. Persist only lifecycle facts on `Server` (its status and
//! `container_id`); whether a container is running is read from Docker, never stored. Lifecycle
//! changes run as queued jobs, so callers (checkout, billing, handlers) call these functions and
//! return immediately. Billing's suspensions, cancellations, and terminations reach the runtime
//! through the listeners in `crate::listeners::billing`.

pub mod allocations;
pub mod archives;
pub mod backups;
pub mod console;
pub mod disk;
pub mod docker;
pub mod environment;
pub mod files;
pub mod jobs;
pub mod live;
pub mod simulator;
pub mod spec;
pub mod stats;

use std::path::{Path, PathBuf};
use std::time::Duration;

use laravel::cache;
use laravel::errors::Status;
use laravel::model::update;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

pub use docker::{ContainerInfo, ContainerUsage, Docker, Engine};
pub use jobs::{DestroyServer, InstallServer, PowerServer};
pub use simulator::Simulator;

use crate::models::{GameTemplate, Server, ServerStatus, Setting};
use crate::settings;

#[derive(Debug, thiserror::Error, Status)]
pub enum RuntimeError {
    #[error("The game server node is offline. Try again in a minute.")]
    #[status(503)]
    NodeOffline,

    #[error("This server is suspended.")]
    #[status(409)]
    Suspended,

    #[error("This server isn't ready yet.")]
    #[status(409)]
    NotInstalled,

    #[error("This server is using more disk space than its plan allows. Free some space first.")]
    #[status(409)]
    OverDiskLimit,

    #[error("This server isn't running.")]
    #[status(409)]
    NotRunning,

    #[error("This server is being restored from a backup. Try again once the restore is done.")]
    #[status(409)]
    Restoring,

    #[error("Console commands can't contain line breaks or control characters.")]
    #[status(422)]
    InvalidCommand,

    #[error("{0}")]
    #[status(422)]
    InvalidTemplate(String),

    #[error("Docker failed: {message}")]
    Docker { status: Option<u16>, message: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PowerAction {
    Start,
    Stop,
    Restart,
    Kill,
}

/// What a server is doing right now, as the server page shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerState {
    /// Docker can't be reached, so nothing is known.
    NodeOffline,
    Installing,
    InstallFailed,
    Suspended,
    Stopped,
    /// Asked to start, or running before the template's ready pattern appeared in the log.
    Starting,
    Running,
    /// Asked to stop, restart, or be killed, and still running.
    Stopping,
    /// A backup is being restored; the server stays stopped until it's done.
    Restoring,
}

/// A power action that was asked for and hasn't shown in the container yet, remembered so every
/// viewer sees `starting` or `stopping` straight away rather than once the queued job runs.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct PendingPower {
    action: PowerAction,
    /// When the container that was running at the time started, so a restart's new run isn't
    /// mistaken for the old one still stopping.
    started_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ServerState {
    pub state: PowerState,
    /// 100 is one full core, like `cpu_limit_percent`.
    pub cpu_percent: f64,
    pub cpu_limit_percent: u32,
    pub memory_bytes: u64,
    pub memory_limit_bytes: u64,
    pub disk_bytes: u64,
    pub disk_limit_bytes: u64,
    pub uptime_seconds: Option<i64>,
    pub exit_code: Option<i64>,
    pub oom_killed: bool,
    pub message: Option<String>,
}

/// Queues the install: ports, data directory, image pull, and container. The server ends up
/// `active` (and started) or `install_failed` with the reason in `install_error`.
pub async fn provision(server: &Server) -> laravel::Result<()> {
    InstallServer {
        server: server.clone(),
        wipe: false,
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Queues a reinstall from the template, keeping or wiping the server's files.
pub async fn reinstall(server: &mut Server, keep_data: bool) -> laravel::Result<()> {
    guard_suspended(server)?;
    backups::guard_restoring(server).await?;

    update!(server {
        status: ServerStatus::Installing,
        install_error: None::<String>,
    })
    .await?;

    InstallServer {
        server: server.clone(),
        wipe: !keep_data,
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Queues a power action. Suspended or uninstalled servers can't start; stopping and killing
/// always work.
pub async fn power(server: &Server, action: PowerAction) -> laravel::Result<()> {
    backups::guard_restoring(server).await?;

    if matches!(action, PowerAction::Start | PowerAction::Restart) {
        guard_startable(server).await?;
    }

    remember_pending(server, action).await?;

    PowerServer {
        server: server.clone(),
        action,
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Queues the server's removal: its container, files, backups, and ports, then the record.
pub async fn destroy(server: &mut Server) -> laravel::Result<()> {
    update!(server {
        status: ServerStatus::Deleting
    })
    .await?;

    DestroyServer { server: server.clone() }.dispatch().await?;

    Ok(())
}

/// Queues removing a server that billing ended (cancelled or terminated): its container, files,
/// backups, and ports. The record stays, so the customer's billing history keeps its server.
pub async fn remove(server: &Server) -> laravel::Result<()> {
    DestroyServer { server: server.clone() }.dispatch().await?;

    Ok(())
}

/// Writes a command to the server's console.
pub async fn send_command(server: &Server, command: &str) -> laravel::Result<()> {
    guard_suspended(server)?;

    if server.status != ServerStatus::Active {
        return Err(RuntimeError::NotInstalled.into());
    }

    if command.trim().is_empty() || command.chars().any(char::is_control) {
        return Err(RuntimeError::InvalidCommand.into());
    }

    let template = GameTemplate::find_or_fail(server.game_template_id).await?;
    let docker = laravel::resolve::<dyn Docker>().await?;
    let name = spec::container_name(server);

    let running = docker.inspect_container(&name).await?.is_some_and(|info| info.running);
    if !running {
        return Err(RuntimeError::NotRunning.into());
    }

    match &template.console_exec {
        Some(program) if !program.trim().is_empty() => {
            docker
                .exec(&name, vec![program.trim().to_owned(), command.to_owned()])
                .await
        }
        _ => docker.write_stdin(&name, command).await,
    }
}

/// What the server's container is doing, without its resource use, and what Docker said about
/// it. Never fails because Docker is down: that reads as `NodeOffline`.
pub async fn power_state(server: &Server) -> laravel::Result<(PowerState, Option<ContainerInfo>)> {
    match server.status {
        ServerStatus::Installing => return Ok((PowerState::Installing, None)),
        ServerStatus::InstallFailed => return Ok((PowerState::InstallFailed, None)),
        _ => {}
    }

    if backups::is_restoring(server).await? {
        return Ok((PowerState::Restoring, None));
    }

    let docker = laravel::resolve::<dyn Docker>().await?;
    let info = match docker.inspect_container(&spec::container_name(server)).await {
        Ok(info) => info,
        Err(error) if is_offline(&error) => return Ok((PowerState::NodeOffline, None)),
        Err(error) => return Err(error),
    };

    if server.status == ServerStatus::Suspended {
        return Ok((PowerState::Suspended, info));
    }

    let pending: Option<PendingPower> = cache::get(&pending_key(server)).await?;
    let state = match &info {
        Some(info) if info.running => {
            let stopping = pending
                .as_ref()
                .is_some_and(|pending| pending.action != PowerAction::Start && pending.started_at == info.started_at);

            if stopping {
                PowerState::Stopping
            } else if console::is_ready(server, info).await? {
                PowerState::Running
            } else {
                PowerState::Starting
            }
        }
        _ if pending.is_some_and(|pending| matches!(pending.action, PowerAction::Start | PowerAction::Restart)) => {
            PowerState::Starting
        }
        _ => PowerState::Stopped,
    };

    Ok((state, info))
}

/// Reads the server's live state. Never fails because Docker is down: that reads as `NodeOffline`.
pub async fn status(server: &Server) -> laravel::Result<ServerState> {
    let mut state = ServerState {
        state: PowerState::Stopped,
        cpu_percent: 0.0,
        cpu_limit_percent: server.limits.cpu_percent,
        memory_bytes: 0,
        memory_limit_bytes: u64::from(server.limits.memory_mb) * 1024 * 1024,
        disk_bytes: 0,
        disk_limit_bytes: disk::limit_bytes(server),
        uptime_seconds: None,
        exit_code: None,
        oom_killed: false,
        message: None,
    };

    if !matches!(server.status, ServerStatus::Installing | ServerStatus::Deleting) {
        state.disk_bytes = disk::current_usage(server).await?;
    }

    let (power, info) = power_state(server).await?;
    state.state = power;
    if power == PowerState::InstallFailed {
        state.message = server.install_error.clone();
    }

    let Some(info) = info else {
        return Ok(state);
    };

    if !info.running {
        state.exit_code = info.exit_code;
        state.oom_killed = info.oom_killed;
        return Ok(state);
    }

    let docker = laravel::resolve::<dyn Docker>().await?;
    if let Ok(Some(usage)) = docker.container_stats(&spec::container_name(server)).await {
        state.cpu_percent = (usage.cpu_percent * 10.0).round() / 10.0;
        state.memory_bytes = usage.memory_bytes;
    }

    state.uptime_seconds = info.started_at.as_deref().and_then(uptime);

    Ok(state)
}

/// Whether the server's startup settings changed since its container was last created, so they
/// apply only after a restart.
pub async fn needs_restart(server: &Server) -> laravel::Result<bool> {
    Ok(cache::get::<bool>(&restart_key(server)).await?.unwrap_or(false))
}

/// Notes that the server's startup settings changed while its container exists.
pub async fn changed_startup(server: &Server) -> laravel::Result<()> {
    cache::put(&restart_key(server), true, 30.days()).await
}

pub(crate) async fn applied_startup(server: &Server) -> laravel::Result<()> {
    cache::forget(&restart_key(server)).await?;

    Ok(())
}

/// The host directory mounted into a server's container.
pub fn data_dir(settings: &settings::Docker, server: &Server) -> PathBuf {
    absolute(&settings.data_path).join(server.uuid.to_string())
}

pub(crate) fn absolute(path: &str) -> PathBuf {
    std::path::absolute(Path::new(path)).unwrap_or_else(|_| PathBuf::from(path))
}

pub(crate) async fn docker_settings() -> laravel::Result<settings::Docker> {
    Setting::get::<settings::Docker>().await
}

pub(crate) fn is_offline(error: &laravel::Error) -> bool {
    matches!(error.downcast_ref::<RuntimeError>(), Some(RuntimeError::NodeOffline))
}

fn guard_suspended(server: &Server) -> laravel::Result<()> {
    if server.status == ServerStatus::Suspended {
        return Err(RuntimeError::Suspended.into());
    }

    Ok(())
}

async fn guard_startable(server: &Server) -> laravel::Result<()> {
    guard_suspended(server)?;

    if server.status != ServerStatus::Active {
        return Err(RuntimeError::NotInstalled.into());
    }

    if disk::is_over_limit(server).await? {
        return Err(RuntimeError::OverDiskLimit.into());
    }

    Ok(())
}

async fn remember_pending(server: &Server, action: PowerAction) -> laravel::Result<()> {
    let docker = laravel::resolve::<dyn Docker>().await?;
    let started_at = docker
        .inspect_container(&spec::container_name(server))
        .await
        .ok()
        .flatten()
        .filter(|info| info.running)
        .and_then(|info| info.started_at);
    let stop_timeout = Duration::from_secs(docker_settings().await?.stop_timeout_seconds.into());
    let lasts = match action {
        PowerAction::Start => Duration::from_secs(120),
        PowerAction::Stop | PowerAction::Kill => stop_timeout + Duration::from_secs(30),
        PowerAction::Restart => stop_timeout + Duration::from_secs(150),
    };

    cache::put(&pending_key(server), PendingPower { action, started_at }, lasts).await
}

fn pending_key(server: &Server) -> String {
    format!("runtime:power:{}", server.uuid)
}

fn restart_key(server: &Server) -> String {
    format!("runtime:restart:{}", server.uuid)
}

/// Seconds since an RFC 3339 start time.
pub fn uptime(started_at: &str) -> Option<i64> {
    let started: laravel::time::Timestamp = started_at.parse().ok()?;

    Some((laravel::now().timestamp().as_second() - started.as_second()).max(0))
}
