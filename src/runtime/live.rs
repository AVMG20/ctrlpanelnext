//! The server page's live connection. While anyone has a server's page open, one task follows the
//! server for all of them: it relays the console, publishes the server's state whenever it
//! changes, and samples its stats every second instead of the tick's ten. It stops [`GRACE`] after
//! the last viewer leaves, so a refresh or a brief drop resumes without missing a line.

use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use futures::stream::BoxStream;
use serde::Serialize;

use crate::models::{GameTemplate, Server, ServerStatus};
use crate::realtime::{Hub, Topic, Viewer};
use crate::runtime::stats::{self, Samples};
use crate::runtime::{self, ContainerInfo, ContainerUsage, Docker, PowerState, console, disk, spec};

/// How long a server's live task outlives its last viewer.
pub const GRACE: Duration = Duration::from_secs(30);
const TICK: Duration = Duration::from_secs(1);
const RETRY: Duration = Duration::from_secs(3);

pub fn topic_key(server: &Server) -> String {
    format!("server:{}", server.uuid)
}

/// Joins the server's live topic, starting its live task for the first viewer.
pub async fn watch(server: &Server) -> laravel::Result<Viewer> {
    let hub: Arc<Hub> = laravel::resolve::<Hub>().await?.into();
    let source = Arc::clone(&hub);
    let watched = server.clone();

    Ok(hub.join(&topic_key(server), move |topic| {
        laravel::task::spawn(follow(source, topic, watched));
    }))
}

/// What a server page shows about the server, sent whenever it changes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LiveState {
    pub state: PowerState,
    /// When the running container started, in Unix milliseconds; pages count the uptime from it.
    pub started_at: Option<i64>,
    pub exit_code: Option<i64>,
    pub oom_killed: bool,
    pub message: Option<String>,
    pub disk_bytes: u64,
    pub disk_limit_bytes: u64,
    pub memory_limit_bytes: u64,
    /// 100 is one full core.
    pub cpu_limit_percent: u32,
}

async fn follow(hub: Arc<Hub>, topic: Arc<Topic>, server: Server) {
    let uuid = server.uuid;
    tracing::info!(server = %uuid, "a server page opened: sampling the server every second");

    let mut follower = Follower::new(Arc::clone(&topic), server);
    tokio::select! {
        () = hub.abandoned(&topic, GRACE) => {}
        () = follower.run_forever() => {}
    }

    tracing::info!(server = %uuid, "nobody is watching: sampling the server every ten seconds");
}

type Lines = BoxStream<'static, laravel::Result<String>>;
type Usages = BoxStream<'static, laravel::Result<ContainerUsage>>;

struct Follower {
    topic: Arc<Topic>,
    server: Server,
    lines: Option<Lines>,
    usages: Option<Usages>,
    /// The engine can't stream stats, so they're read every tick.
    polls_stats: bool,
    /// When the run whose output is followed started.
    attached_to: Option<String>,
    seeded: bool,
    install_lines: usize,
    disk_bytes: u64,
    last: Option<LiveState>,
}

impl Follower {
    fn new(topic: Arc<Topic>, server: Server) -> Self {
        Self {
            topic,
            server,
            lines: None,
            usages: None,
            polls_stats: false,
            attached_to: None,
            seeded: false,
            install_lines: 0,
            disk_bytes: 0,
            last: None,
        }
    }

    async fn run_forever(&mut self) {
        loop {
            if let Err(error) = self.run().await {
                laravel::report(error);
            }

            self.lines = None;
            self.usages = None;
            tokio::time::sleep(RETRY).await;
        }
    }

    async fn run(&mut self) -> laravel::Result<()> {
        let docker = laravel::resolve::<dyn Docker>().await?;
        let samples = laravel::resolve::<Samples>().await?;
        let template = GameTemplate::find_or_fail(self.server.game_template_id).await?;
        let ready = console::ready_pattern(&template);
        let name = spec::container_name(&self.server);

        if !self.seeded {
            self.seed(&*docker, &name).await?;
            self.seeded = true;
        }
        self.refresh(&*docker, &name, &samples, true).await?;

        let mut ticker = tokio::time::interval(TICK);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        ticker.reset();

        loop {
            tokio::select! {
                line = next(&mut self.lines) => match line {
                    Some(Ok(line)) => {
                        let is_ready = ready.as_ref().is_some_and(|ready| ready.is_match(&line));
                        self.topic.append("line", console::truncated(line));

                        if is_ready {
                            console::mark_ready(&self.server, self.attached_to.as_deref()).await?;
                            self.refresh(&*docker, &name, &samples, false).await?;
                        }
                    }
                    _ => self.lines = None,
                },
                usage = next(&mut self.usages) => match usage {
                    Some(Ok(usage)) => self.record(&samples, Some(usage)),
                    _ => self.usages = None,
                },
                _ = ticker.tick() => self.refresh(&*docker, &name, &samples, true).await?,
                () = self.topic.poked() => self.refresh(&*docker, &name, &samples, false).await?,
            }
        }
    }

    /// Fills the journal with the recent output, after attaching to the running container so a
    /// line printed in between is never lost.
    async fn seed(&mut self, docker: &dyn Docker, name: &str) -> laravel::Result<()> {
        if matches!(
            self.server.status,
            ServerStatus::Installing | ServerStatus::InstallFailed
        ) {
            let lines = console::install_history(&self.server).await?;
            self.install_lines = lines.len();
            lines.into_iter().for_each(|line| self.topic.append("line", line));
            return Ok(());
        }

        if let Some(info) = docker
            .inspect_container(name)
            .await
            .ok()
            .flatten()
            .filter(|info| info.running)
        {
            self.lines = docker.follow_logs(name, None).await.ok();
            self.attached_to = info.started_at;
        }

        for line in console::history(&self.server).await? {
            self.topic.append("line", line);
        }

        Ok(())
    }

    /// Looks at the server again: relays install progress, follows a new run's output and stats,
    /// and publishes the state when it changed. `tick` marks the once-a-second look.
    async fn refresh(&mut self, docker: &dyn Docker, name: &str, samples: &Samples, tick: bool) -> laravel::Result<()> {
        if let Some(server) = self.server.fresh().await? {
            self.server = server;
        }

        let (state, info) = runtime::power_state(&self.server).await?;

        if matches!(state, PowerState::Installing | PowerState::InstallFailed) {
            self.relay_install().await?;
        } else {
            self.install_lines = 0;
        }

        let running = info.as_ref().filter(|info| info.running);
        match running {
            Some(info) => self.follow_run(docker, name, info).await,
            None => self.usages = None,
        }

        if !matches!(self.server.status, ServerStatus::Installing | ServerStatus::Deleting) {
            self.disk_bytes = disk::current_usage(&self.server).await?;
        }

        if tick && self.server.status == ServerStatus::Active && state != PowerState::NodeOffline {
            if running.is_none() {
                self.record(samples, None);
            } else if self.polls_stats
                && let Ok(usage) = docker.container_stats(name).await
            {
                self.record(samples, usage);
            }
        }

        self.publish(state, info.as_ref());

        Ok(())
    }

    async fn follow_run(&mut self, docker: &dyn Docker, name: &str, info: &ContainerInfo) {
        if self.lines.is_none() {
            // A new run's output is read from its start, so lines printed before attaching show too...
            let since = (info.started_at != self.attached_to)
                .then(|| console::started_at_seconds(info))
                .flatten();
            self.lines = docker.follow_logs(name, since).await.ok();
            self.attached_to.clone_from(&info.started_at);
        }

        if self.usages.is_none() && !self.polls_stats {
            match docker.stream_stats(name).await {
                Ok(Some(usages)) => self.usages = Some(usages),
                Ok(None) => self.polls_stats = true,
                Err(_) => {}
            }
        }
    }

    async fn relay_install(&mut self) -> laravel::Result<()> {
        let lines = console::install_history(&self.server).await?;
        if lines.len() < self.install_lines {
            self.install_lines = 0;
        }

        for line in lines.iter().skip(self.install_lines) {
            self.topic.append("line", line);
        }
        self.install_lines = lines.len();

        Ok(())
    }

    fn record(&self, samples: &Samples, usage: Option<ContainerUsage>) {
        let sample = samples.record(self.server.id, usage, self.disk_bytes, stats::now_ms());

        self.topic.publish("stats", sample);
    }

    fn publish(&mut self, state: PowerState, info: Option<&ContainerInfo>) {
        let running = info.filter(|info| info.running);
        let stopped = info.filter(|info| !info.running);
        let live = LiveState {
            state,
            started_at: running
                .and_then(|info| info.started_at.as_deref())
                .and_then(|started_at| started_at.parse::<laravel::time::Timestamp>().ok())
                .map(|started_at| started_at.as_millisecond()),
            exit_code: stopped.and_then(|info| info.exit_code),
            oom_killed: stopped.is_some_and(|info| info.oom_killed),
            message: (state == PowerState::InstallFailed)
                .then(|| self.server.install_error.clone())
                .flatten(),
            disk_bytes: self.disk_bytes,
            disk_limit_bytes: disk::limit_bytes(&self.server),
            memory_limit_bytes: u64::from(self.server.limits.memory_mb) * 1024 * 1024,
            cpu_limit_percent: self.server.limits.cpu_percent,
        };

        if self.last.as_ref() != Some(&live) {
            self.topic.remember("state", &live);
            self.last = Some(live);
        }
    }
}

async fn next<T>(stream: &mut Option<BoxStream<'static, T>>) -> Option<T> {
    match stream {
        Some(stream) => stream.next().await,
        None => pending().await,
    }
}
