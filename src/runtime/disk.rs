//! Disk limits. Docker doesn't enforce quotas on bind mounts, so, like Wings, the panel measures
//! each server's data directory, refuses starts and writes over the limit, and stops servers that
//! grow past it. XFS project quotas are the kernel-enforced alternative (see `docs/security.md`).

use std::path::{Path, PathBuf};

use laravel::cache;
use laravel::prelude::*;

use crate::models::{Server, ServerStatus};
use crate::runtime::{self, Docker, PowerAction, PowerServer, spec};

const MIB: u64 = 1024 * 1024;

pub fn limit_bytes(server: &Server) -> u64 {
    u64::from(server.limits.disk_mb) * MIB
}

/// The server's usage as measured in the last few minutes, measuring it now if it wasn't.
pub async fn current_usage(server: &Server) -> laravel::Result<u64> {
    match cache::get(&key(server)).await? {
        Some(bytes) => Ok(bytes),
        None => usage(server).await,
    }
}

/// Measures the server's data directory now and remembers the result for a few minutes, so the
/// console and file manager don't walk a large world on every request.
pub async fn usage(server: &Server) -> laravel::Result<u64> {
    let settings = runtime::docker_settings().await?;
    let bytes = measure(runtime::data_dir(&settings, server)).await?;

    cache::put(&key(server), bytes, 3.minutes()).await?;

    Ok(bytes)
}

/// Forgets the remembered usage after the panel itself changed the server's files.
pub async fn forget(server: &Server) -> laravel::Result<()> {
    cache::forget(&key(server)).await?;

    Ok(())
}

pub async fn is_over_limit(server: &Server) -> laravel::Result<bool> {
    Ok(usage(server).await? > limit_bytes(server))
}

/// How many more bytes the server may write.
pub async fn remaining(server: &Server) -> laravel::Result<u64> {
    Ok(limit_bytes(server).saturating_sub(current_usage(server).await?))
}

/// Measures every active server and stops the running ones that are over their limit. The
/// schedule runs this every few minutes.
pub async fn enforce_limits() -> laravel::Result<()> {
    let servers = Server::query()
        .filter(Server::status.eq(ServerStatus::Active))
        .get()
        .await?;
    let docker = laravel::resolve::<dyn Docker>().await?;

    for server in servers {
        if !is_over_limit(&server).await? {
            continue;
        }

        let running = match docker.inspect_container(&spec::container_name(&server)).await {
            Ok(info) => info.is_some_and(|info| info.running),
            Err(error) if runtime::is_offline(&error) => return Ok(()),
            Err(error) => return Err(error),
        };

        if running {
            tracing::warn!(server = %server.uuid, "stopping a server that is over its disk limit");

            PowerServer {
                server,
                action: PowerAction::Stop,
            }
            .dispatch()
            .await?;
        }
    }

    Ok(())
}

/// The bytes under a directory, without following symlinks. A missing directory is empty.
pub async fn measure(path: PathBuf) -> laravel::Result<u64> {
    Ok(laravel::task::spawn_blocking(move || walk(&path)).await?)
}

fn walk(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };

    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => walk(&entry.path()),
            Ok(metadata) if metadata.is_file() => metadata.len(),
            _ => 0,
        })
        .sum()
}

fn key(server: &Server) -> String {
    format!("runtime:disk:{}", server.uuid)
}
