//! Console output: the recent lines a console shows on connect, the template's ready pattern that
//! marks a server as running, and the install progress shown while a server installs. The live
//! stream itself is `runtime::live`.

use laravel::cache;
use laravel::prelude::*;
use regex::Regex;

use crate::models::{GameTemplate, Server, ServerStatus};
use crate::runtime::{self, ContainerInfo, Docker, spec};

/// Lines sent when a console connects.
pub const HISTORY_LINES: usize = 150;
const INSTALL_LINES: usize = 200;
const MAX_LINE_LENGTH: usize = 4096;

/// The recent lines a console shows on connect: install progress while installing, otherwise
/// the container's output.
pub async fn history(server: &Server) -> laravel::Result<Vec<String>> {
    if matches!(server.status, ServerStatus::Installing | ServerStatus::InstallFailed) {
        return install_history(server).await;
    }

    let docker = laravel::resolve::<dyn Docker>().await?;

    match docker.logs(&spec::container_name(server), HISTORY_LINES, None).await {
        Ok(lines) => Ok(lines.into_iter().map(truncated).collect()),
        Err(error) if runtime::is_offline(&error) => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Whether the template's ready pattern has appeared since the container last started. Templates
/// without one count as ready as soon as the container runs.
pub async fn is_ready(server: &Server, info: &ContainerInfo) -> laravel::Result<bool> {
    let template = GameTemplate::find_or_fail(server.game_template_id).await?;
    let Some(ready) = ready_pattern(&template) else {
        return Ok(true);
    };

    let key = ready_key(server, info.started_at.as_deref());
    if cache::get::<bool>(&key).await?.unwrap_or(false) {
        return Ok(true);
    }

    let Some(since) = started_at_seconds(info) else {
        return Ok(false);
    };

    let docker = laravel::resolve::<dyn Docker>().await?;
    let lines = docker
        .logs(&spec::container_name(server), 500, Some(since))
        .await
        .unwrap_or_default();
    let matched = lines.iter().any(|line| ready.is_match(line));

    if matched {
        cache::put(&key, true, 7.days()).await?;
    }

    Ok(matched)
}

pub async fn record_install(server: &Server, line: &str) -> laravel::Result<()> {
    let mut lines = install_history(server).await?;
    lines.push(truncated(line.to_owned()));

    let overflow = lines.len().saturating_sub(INSTALL_LINES);
    lines.drain(..overflow);

    cache::put(&install_key(server), lines, 1.days()).await
}

pub async fn install_history(server: &Server) -> laravel::Result<Vec<String>> {
    Ok(cache::get(&install_key(server)).await?.unwrap_or_default())
}

pub async fn clear_install(server: &Server) -> laravel::Result<()> {
    cache::forget(&install_key(server)).await?;

    Ok(())
}

pub(crate) async fn mark_ready(server: &Server, started_at: Option<&str>) -> laravel::Result<()> {
    cache::put(&ready_key(server, started_at), true, 7.days()).await
}

pub(crate) fn ready_pattern(template: &GameTemplate) -> Option<Regex> {
    template
        .ready_pattern
        .as_deref()
        .filter(|pattern| !pattern.trim().is_empty())
        .and_then(|pattern| Regex::new(pattern).ok())
}

pub(crate) fn started_at_seconds(info: &ContainerInfo) -> Option<i64> {
    let started: laravel::time::Timestamp = info.started_at.as_deref()?.parse().ok()?;

    Some(started.as_second())
}

pub(crate) fn truncated(mut line: String) -> String {
    if line.len() > MAX_LINE_LENGTH {
        let mut end = MAX_LINE_LENGTH;
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        line.truncate(end);
    }

    line
}

fn ready_key(server: &Server, started_at: Option<&str>) -> String {
    format!("runtime:ready:{}:{}", server.uuid, started_at.unwrap_or_default())
}

fn install_key(server: &Server) -> String {
    format!("runtime:install:{}", server.uuid)
}
