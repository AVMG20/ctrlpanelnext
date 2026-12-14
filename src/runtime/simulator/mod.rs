//! A simulated Docker Engine for demo mode (`APP_DEMO=true`), so the whole panel works on a host
//! without a Docker socket. Containers live in the cache store, which the web server and the queue
//! worker share, so every process sees the same container. A container's output is scripted per
//! game (`games`) and stamped ahead of time, so a boot unfolds over a few seconds without a
//! background task, and its resource use is a smooth function of the time, so every process reads
//! the same numbers. Files are real: a new container gets a small starter tree in its data
//! directory, which the file manager, archives, and backups work on as usual.

mod games;

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use bollard::models::{ContainerCreateBody, NetworkCreateRequest};
use futures::StreamExt;
use futures::stream::BoxStream;
use laravel::cache;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{GameTemplate, Server};
use crate::runtime::{ContainerInfo, ContainerUsage, Docker, RuntimeError, console, spec};

use games::{Env, Game, Script};

const MIB: u64 = 1024 * 1024;
const KEEP_DAYS: i64 = 30;
/// The output a container keeps, like Docker's capped log file.
const MAX_LINES: usize = 600;
/// How often a followed log looks for new lines.
const POLL: Duration = Duration::from_millis(250);
/// Lines are stamped at least this far ahead, so a follower never polls past one still being written.
const LEAD_MS: i64 = 120;

/// The simulated engine. It keeps no state of its own; see the module docs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Simulator;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Container {
    game: Game,
    image: String,
    env: Env,
    data_dir: Option<PathBuf>,
    memory_limit: u64,
    /// 100 is one full core.
    cpu_limit: f64,
    ready_pattern: Option<String>,
    stop_command: Option<String>,
    console_exec: Option<String>,
    /// When the current or last run started, in Unix milliseconds.
    started_at: Option<i64>,
    /// When the current run ends (or ended), once it was told to stop.
    stops_at: Option<i64>,
    exit_code: Option<i64>,
    lines: Vec<(i64, String)>,
}

impl Container {
    fn is_running(&self, now: i64) -> bool {
        self.started_at.is_some() && self.stops_at.is_none_or(|stops_at| now < stops_at)
    }

    fn info(&self, now: i64) -> ContainerInfo {
        let running = self.is_running(now);

        ContainerInfo {
            running,
            restarting: false,
            oom_killed: false,
            exit_code: (!running).then_some(self.exit_code).flatten(),
            started_at: self.started_at.and_then(rfc3339),
        }
    }

    fn append(&mut self, script: Script) {
        self.lines.extend(script.lines);

        let overflow = self.lines.len().saturating_sub(MAX_LINES);
        self.lines.drain(..overflow);
    }

    /// Ends the current run once the game's shutdown log has printed.
    fn shut_down(&mut self, now: i64, exit_code: i64) {
        let mut script = Script::starting_at(now + LEAD_MS);
        self.game.shutdown(&mut script, &self.env);
        let stops_at = script.end() + 200;

        self.append(script);
        self.stops_at = Some(stops_at);
        self.exit_code = Some(exit_code);
    }

    fn console(&mut self, now: i64, line: &str) {
        let line = line.trim();
        let stops = self.stop_command.as_deref() == Some(line) || self.game.quit_command() == Some(line);

        if stops {
            self.shut_down(now, 0);
            return;
        }

        let mut script = Script::starting_at(now + LEAD_MS);
        self.game.reply(&mut script, &self.env, line);
        self.append(script);
    }

    fn usage(&self, seed: u64, now: i64) -> ContainerUsage {
        let since_start = now - self.started_at.unwrap_or(now);

        usage_at(self.game, seed, self.memory_limit, self.cpu_limit, since_start, now)
    }
}

impl Simulator {
    /// What a server's simulated container uses at `at` (Unix milliseconds) in a run that started
    /// long ago: the same curve its live stats follow, for backfilling charts.
    pub fn steady_usage(server: &Server, at: i64) -> ContainerUsage {
        let game = Game::from_image(&server.image);
        let memory_limit = u64::from(server.limits.memory_mb) * MIB;
        let cpu_limit = cpu_limit(server.limits.cpu_percent);

        usage_at(
            game,
            games::hash(&spec::container_name(server)),
            memory_limit,
            cpu_limit,
            at,
            at,
        )
    }

    async fn load(name: &str) -> laravel::Result<Option<Container>> {
        cache::get(&key(name)).await
    }

    async fn find(name: &str) -> laravel::Result<Container> {
        Self::load(name).await?.ok_or_else(|| missing(name))
    }

    async fn save(name: &str, container: &Container) -> laravel::Result<()> {
        cache::put(&key(name), container, KEEP_DAYS.days()).await
    }

    /// Changes a container under a lock, since the web server and the worker both write them.
    async fn change<T>(name: &str, change: impl FnOnce(&mut Container) -> T) -> laravel::Result<T> {
        cache::lock(&format!("simulator:lock:{name}"), 10.seconds())?
            .block(5.seconds())
            .get(|| async move {
                let mut container = Self::find(name).await?;
                let changed = change(&mut container);
                Self::save(name, &container).await?;

                Ok(changed)
            })
            .await
    }

    async fn container_from(config: &ContainerCreateBody) -> laravel::Result<Container> {
        let image = config.image.clone().unwrap_or_default();
        let host = config.host_config.clone().unwrap_or_default();
        let env = config
            .env
            .iter()
            .flatten()
            .filter_map(|pair| pair.split_once('='))
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect();
        let cpu_limit = match (host.cpu_quota, host.cpu_period) {
            (Some(quota), Some(period)) if period > 0 => quota as f64 * 100.0 / period as f64,
            _ => cpu_limit(0),
        };
        let template = Self::template(config).await?;

        Ok(Container {
            game: Game::from_image(&image),
            data_dir: host
                .mounts
                .iter()
                .flatten()
                .find_map(|mount| mount.source.as_deref().map(PathBuf::from)),
            memory_limit: host.memory.map_or(1024 * MIB, |memory| memory.max(0) as u64),
            cpu_limit,
            ready_pattern: template.as_ref().and_then(|template| template.ready_pattern.clone()),
            stop_command: template
                .as_ref()
                .map(|template| template.stop_command.trim().to_owned())
                .filter(|command| !command.is_empty()),
            console_exec: template
                .as_ref()
                .and_then(|template| template.console_exec.clone())
                .filter(|program| !program.trim().is_empty()),
            image,
            env,
            started_at: None,
            stops_at: None,
            exit_code: None,
            lines: Vec::new(),
        })
    }

    /// The game template of the server a container is for, found through its label.
    async fn template(config: &ContainerCreateBody) -> laravel::Result<Option<GameTemplate>> {
        let uuid = config
            .labels
            .as_ref()
            .and_then(|labels| labels.get(spec::SERVER_LABEL))
            .and_then(|uuid| Uuid::parse_str(uuid).ok());
        let Some(uuid) = uuid else {
            return Ok(None);
        };
        let Some(server) = Server::first_where(Server::uuid.eq(uuid)).await? else {
            return Ok(None);
        };

        GameTemplate::find(server.game_template_id).await
    }
}

#[async_trait]
impl Docker for Simulator {
    async fn ping(&self) -> laravel::Result<()> {
        Ok(())
    }

    async fn ensure_network(&self, _network: NetworkCreateRequest) -> laravel::Result<()> {
        Ok(())
    }

    async fn pull_image(&self, image: &str, progress: &(dyn Fn(String) + Send + Sync)) -> laravel::Result<()> {
        let (repository, tag) = image.rsplit_once(':').unwrap_or((image, "latest"));
        let pulled = format!("simulator:image:{image}");

        progress(format!("{tag}: Pulling from {repository}"));

        if cache::has(&pulled).await? {
            progress(format!("Digest: sha256:{}", digest(image, 0)));
            progress(format!("Status: Image is up to date for {image}"));
            return Ok(());
        }

        let layers: Vec<String> = (1..=5).map(|layer| digest(image, layer)[..12].to_owned()).collect();
        for layer in &layers {
            progress(format!("{layer}: Pulling fs layer"));
        }
        for layer in &layers {
            tokio::time::sleep(Duration::from_millis(90)).await;
            progress(format!("{layer}: Verifying Checksum"));
            progress(format!("{layer}: Download complete"));
        }
        for layer in &layers {
            tokio::time::sleep(Duration::from_millis(60)).await;
            progress(format!("{layer}: Pull complete"));
        }
        progress(format!("Digest: sha256:{}", digest(image, 0)));
        progress(format!("Status: Downloaded newer image for {image}"));

        cache::put(&pulled, true, KEEP_DAYS.days()).await
    }

    async fn create_container(&self, name: &str, config: ContainerCreateBody) -> laravel::Result<String> {
        let container = Self::container_from(&config).await?;

        if let Some(data_dir) = container.data_dir.clone() {
            let files = container.game.starter_files(&container.env, games::hash(name));
            laravel::task::spawn_blocking(move || write_starter_files(&data_dir, files)).await??;
        }

        Self::save(name, &container).await?;

        Ok(format!("sim{}", &digest(name, 0)[..20]))
    }

    async fn remove_container(&self, name: &str) -> laravel::Result<()> {
        cache::forget(&key(name)).await?;

        Ok(())
    }

    async fn start_container(&self, name: &str) -> laravel::Result<()> {
        let now = now_ms();

        Self::change(name, |container| {
            if container.is_running(now) {
                return;
            }

            let started_at = now - now.rem_euclid(1000);
            let mut script = Script::starting_at(now + LEAD_MS);
            container.game.boot(&mut script, &container.env, &container.image);

            let pattern = container
                .ready_pattern
                .as_deref()
                .filter(|pattern| !pattern.trim().is_empty())
                .and_then(|pattern| regex::Regex::new(pattern).ok());
            if let Some(pattern) = pattern
                && !script.lines.iter().any(|(_, line)| pattern.is_match(line))
                && let Some(line) = games::ready_line(&pattern)
            {
                script.line(300, line);
            }

            container.started_at = Some(started_at);
            container.stops_at = None;
            container.exit_code = None;
            container.append(script);
        })
        .await
    }

    async fn stop_container(&self, name: &str, timeout: Duration) -> laravel::Result<()> {
        let now = now_ms();
        let stops_at = Self::change(name, |container| {
            if container.is_running(now) && container.stops_at.is_none() {
                let exit_code = if container.game == Game::Generic { 143 } else { 0 };
                container.shut_down(now, exit_code);
            }
            container.stops_at
        })
        .await;

        let stops_at = match stops_at {
            Err(error) if super::docker::is_not_found(&error) => return Ok(()),
            stops_at => stops_at?,
        };
        let wait = stops_at.map_or(0, |stops_at| (stops_at - now).max(0)) as u64;
        tokio::time::sleep(Duration::from_millis(wait).min(timeout)).await;

        Ok(())
    }

    async fn kill_container(&self, name: &str) -> laravel::Result<()> {
        let now = now_ms();
        let killed = Self::change(name, |container| {
            if container.is_running(now) {
                container.stops_at = Some(now);
                container.exit_code = Some(137);
            }
        })
        .await;

        match killed {
            Err(error) if super::docker::is_not_found(&error) => Ok(()),
            killed => killed,
        }
    }

    async fn inspect_container(&self, name: &str) -> laravel::Result<Option<ContainerInfo>> {
        let now = now_ms();

        Ok(Self::load(name).await?.map(|container| container.info(now)))
    }

    async fn container_stats(&self, name: &str) -> laravel::Result<Option<ContainerUsage>> {
        let now = now_ms();

        Ok(Self::load(name)
            .await?
            .filter(|container| container.is_running(now))
            .map(|container| container.usage(games::hash(name), now)))
    }

    async fn stream_stats(
        &self,
        name: &str,
    ) -> laravel::Result<Option<BoxStream<'static, laravel::Result<ContainerUsage>>>> {
        let name = name.to_owned();
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        let samples = futures::stream::unfold((name, ticker), |(name, mut ticker)| async move {
            ticker.tick().await;

            match Simulator.container_stats(&name).await {
                Ok(Some(usage)) => Some((Ok(usage), (name, ticker))),
                Ok(None) => None,
                Err(error) => Some((Err(error), (name, ticker))),
            }
        });

        Ok(Some(samples.boxed()))
    }

    async fn write_stdin(&self, name: &str, line: &str) -> laravel::Result<()> {
        let now = now_ms();

        Self::change(name, |container| {
            if container.is_running(now) {
                container.console(now, line);
            }
        })
        .await
    }

    async fn exec(&self, name: &str, command: Vec<String>) -> laravel::Result<()> {
        let now = now_ms();

        Self::change(name, |container| {
            let is_console = container.console_exec.as_deref().map(str::trim) == command.first().map(String::as_str);

            if is_console && command.len() == 2 && container.is_running(now) {
                container.console(now, &command[1]);
            }
        })
        .await
    }

    async fn logs(&self, name: &str, tail: usize, since: Option<i64>) -> laravel::Result<Vec<String>> {
        let now = now_ms();
        let Some(container) = Self::load(name).await? else {
            return Ok(Vec::new());
        };
        let from = since.map_or(i64::MIN, |since| since.saturating_mul(1000));
        let lines: Vec<String> = container
            .lines
            .into_iter()
            .filter(|(at, _)| *at >= from && *at <= now)
            .map(|(_, line)| line)
            .collect();

        Ok(lines[lines.len().saturating_sub(tail)..].to_vec())
    }

    async fn follow_logs(
        &self,
        name: &str,
        since: Option<i64>,
    ) -> laravel::Result<BoxStream<'static, laravel::Result<String>>> {
        let container = Self::find(name).await?;
        let follow = Follow {
            name: name.to_owned(),
            run: container.started_at,
            seen: since.map_or_else(now_ms, |since| since.saturating_mul(1000) - 1),
        };

        let batches = futures::stream::unfold(Some(follow), |follow| async move {
            let mut follow = follow?;
            match follow.next_lines().await {
                Ok(Some(lines)) => Some((lines.into_iter().map(Ok).collect::<Vec<_>>(), Some(follow))),
                Ok(None) => None,
                Err(error) => Some((vec![Err(error)], None)),
            }
        });

        Ok(batches.flat_map(futures::stream::iter).boxed())
    }
}

/// A followed log: the run it follows and the last moment already read.
struct Follow {
    name: String,
    run: Option<i64>,
    seen: i64,
}

impl Follow {
    /// The lines that appeared since the last look, or `None` once the run is over and read.
    async fn next_lines(&mut self) -> laravel::Result<Option<Vec<String>>> {
        loop {
            let now = now_ms();
            let Some(container) = Simulator::load(&self.name).await? else {
                return Ok(None);
            };
            if container.started_at != self.run && self.run.is_some() {
                return Ok(None);
            }

            let lines: Vec<String> = container
                .lines
                .iter()
                .filter(|(at, _)| *at > self.seen && *at <= now)
                .map(|(_, line)| console::truncated(line.clone()))
                .collect();
            self.seen = now;

            if !lines.is_empty() {
                return Ok(Some(lines));
            }
            if !container.is_running(now) {
                return Ok(None);
            }

            tokio::time::sleep(POLL).await;
        }
    }
}

/// Resource use `since_start` milliseconds into a run: a busy, growing boot, then a smooth random
/// walk around the game's usual load.
fn usage_at(game: Game, seed: u64, memory_limit: u64, cpu_limit: f64, since_start: i64, at: i64) -> ContainerUsage {
    let profile = game.profile();
    let seconds = at as f64 / 1000.0;
    let walk = 0.65 * noise(seed, seconds, 9.0) + 0.35 * noise(seed ^ 0x5bd1, seconds, 47.0);

    let booting = since_start < profile.boot_ms + 4_000;
    let cpu_share = if booting {
        0.7 + 0.25 * noise(seed ^ 0x77, seconds, 1.5)
    } else {
        profile.cpu.0 + profile.cpu.1 * walk
    };

    let settled = profile.memory.0 + profile.memory.1 * noise(seed ^ 0x3c6e, seconds, 120.0);
    let warmed = (since_start as f64 / profile.boot_ms.max(1) as f64).clamp(0.0, 1.0);
    let memory_share = settled * (0.2 + 0.8 * (1.0 - (1.0 - warmed).powi(2)));

    let running = since_start.max(0) as f64 / 1000.0;
    let rx = traffic(running, 1_800.0, 2_400.0, 37.0);
    let tx = traffic(running, 2_600.0, 4_200.0, 23.0);

    ContainerUsage {
        cpu_percent: cpu_limit * cpu_share,
        memory_bytes: (memory_limit as f64 * memory_share) as u64,
        network_rx_bytes: rx as u64,
        network_tx_bytes: tx as u64,
    }
}

/// Bytes sent in `seconds`, at a rate swinging between `base` and `base + swing` per second.
fn traffic(seconds: f64, base: f64, swing: f64, period: f64) -> f64 {
    let wave = std::f64::consts::TAU / period;

    base * seconds + swing / 2.0 * (seconds - (wave * seconds).sin() / wave)
}

/// Smooth value noise between 0 and 1, changing over about `period` seconds.
fn noise(seed: u64, seconds: f64, period: f64) -> f64 {
    let position = seconds / period;
    let step = position.floor();
    let fraction = position - step;
    let value = |step: f64| (games::splitmix(seed ^ (step as i64 as u64)) >> 11) as f64 / (1_u64 << 53) as f64;
    let eased = fraction * fraction * (3.0 - 2.0 * fraction);

    value(step) + (value(step + 1.0) - value(step)) * eased
}

/// An unlimited server counts as two cores, so its charts still have a scale.
fn cpu_limit(cpu_percent: u32) -> f64 {
    if cpu_percent == 0 {
        200.0
    } else {
        f64::from(cpu_percent)
    }
}

fn write_starter_files(data_dir: &Path, files: Vec<(String, Vec<u8>)>) -> laravel::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    if std::fs::read_dir(data_dir)?.next().is_some() {
        return Ok(());
    }

    for (path, contents) in files {
        let target = data_dir.join(&path);
        if path.ends_with('/') {
            std::fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, contents)?;
    }

    Ok(())
}

fn key(name: &str) -> String {
    format!("simulator:container:{name}")
}

fn missing(name: &str) -> laravel::Error {
    RuntimeError::Docker {
        status: Some(404),
        message: format!("No such container: {name}"),
    }
    .into()
}

fn digest(text: &str, salt: u64) -> String {
    use sha2::{Digest, Sha256};

    hex::encode(Sha256::digest(format!("{text}:{salt}")))
}

fn rfc3339(at: i64) -> Option<String> {
    Timestamp::from_millisecond(at).ok().map(|at| at.to_string())
}

fn now_ms() -> i64 {
    laravel::now().timestamp().as_millisecond()
}
