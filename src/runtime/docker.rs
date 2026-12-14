//! The narrow Docker Engine API the runtime needs, so tests can swap in a fake. Everything above
//! this trait is concrete.

use std::future::Future;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use bollard::container::LogOutput;
use bollard::errors::Error as BollardError;
use bollard::exec::{StartExecOptions, StartExecResults};
use bollard::models::{ContainerCreateBody, ContainerStatsResponse, ExecConfig, NetworkCreateRequest};
use bollard::query_parameters::{
    AttachContainerOptions, CreateContainerOptions, CreateImageOptions, KillContainerOptions, LogsOptions,
    RemoveContainerOptions, StatsOptions, StopContainerOptions,
};
use futures::stream::BoxStream;
use futures::{StreamExt, TryStreamExt};
use laravel::container::singleton;
use tokio::io::AsyncWriteExt;

use crate::models::Setting;
use crate::runtime::RuntimeError;
use crate::settings;

/// Quick control calls fail fast so a hung daemon reads as an offline node, not a hung page...
const CONTROL_TIMEOUT: Duration = Duration::from_secs(10);

/// What the runtime reads back about a container.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContainerInfo {
    pub running: bool,
    pub restarting: bool,
    pub oom_killed: bool,
    pub exit_code: Option<i64>,
    /// RFC 3339, as Docker reports it.
    pub started_at: Option<String>,
}

/// One sample of a running container's resource use.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContainerUsage {
    /// 100 is one full CPU core, like a server's `cpu_percent` limit.
    pub cpu_percent: f64,
    pub memory_bytes: u64,
    /// Totals since the container started, across its networks.
    pub network_rx_bytes: u64,
    pub network_tx_bytes: u64,
}

#[async_trait]
pub trait Docker: Send + Sync {
    async fn ping(&self) -> laravel::Result<()>;

    /// Creates the network unless one with its name exists.
    async fn ensure_network(&self, network: NetworkCreateRequest) -> laravel::Result<()>;

    /// Pulls an image, reporting each distinct progress message.
    async fn pull_image(&self, image: &str, progress: &(dyn Fn(String) + Send + Sync)) -> laravel::Result<()>;

    /// Creates a container and returns its ID.
    async fn create_container(&self, name: &str, config: ContainerCreateBody) -> laravel::Result<String>;

    /// Force-removes a container; a missing container is not an error.
    async fn remove_container(&self, name: &str) -> laravel::Result<()>;

    async fn start_container(&self, name: &str) -> laravel::Result<()>;

    /// Sends `SIGTERM`, then `SIGKILL` once `timeout` passes.
    async fn stop_container(&self, name: &str, timeout: Duration) -> laravel::Result<()>;

    async fn kill_container(&self, name: &str) -> laravel::Result<()>;

    /// Returns `None` when the container doesn't exist.
    async fn inspect_container(&self, name: &str) -> laravel::Result<Option<ContainerInfo>>;

    /// Returns `None` when the container doesn't exist or isn't running.
    async fn container_stats(&self, name: &str) -> laravel::Result<Option<ContainerUsage>>;

    /// A sample about every second until the container stops, or `None` when the engine can't
    /// stream and callers should poll [`Docker::container_stats`] instead.
    async fn stream_stats(
        &self,
        name: &str,
    ) -> laravel::Result<Option<BoxStream<'static, laravel::Result<ContainerUsage>>>> {
        let _ = name;
        Ok(None)
    }

    /// Writes one line to the container's stdin.
    async fn write_stdin(&self, name: &str, line: &str) -> laravel::Result<()>;

    /// Runs a program inside the container with exactly these arguments, never through a shell.
    async fn exec(&self, name: &str, command: Vec<String>) -> laravel::Result<()>;

    /// The last `tail` lines of output, optionally only those since `since` (Unix seconds).
    async fn logs(&self, name: &str, tail: usize, since: Option<i64>) -> laravel::Result<Vec<String>>;

    /// Follows output from `since` (Unix seconds), or from the moment this returns when `None`,
    /// until the container stops.
    async fn follow_logs(
        &self,
        name: &str,
        since: Option<i64>,
    ) -> laravel::Result<BoxStream<'static, laravel::Result<String>>>;
}

/// The Docker Engine on this host, reached through the configured socket or `DOCKER_HOST`.
#[derive(Default)]
pub struct Engine {
    client: Mutex<Option<(String, bollard::Docker)>>,
}

#[singleton(as = dyn Docker)]
async fn engine() -> laravel::Result<Engine> {
    Ok(Engine::default())
}

impl Engine {
    async fn client(&self) -> laravel::Result<bollard::Docker> {
        let socket = Setting::get::<settings::Docker>().await?.socket;

        if let Some((cached, client)) = self.client.lock().expect("docker client lock").as_ref()
            && *cached == socket
        {
            return Ok(client.clone());
        }

        let client = if socket.is_empty() {
            bollard::Docker::connect_with_defaults()
        } else {
            bollard::Docker::connect_with_host(&socket)
        }
        .map_err(offline)?;

        *self.client.lock().expect("docker client lock") = Some((socket, client.clone()));

        Ok(client)
    }
}

#[async_trait]
impl Docker for Engine {
    async fn ping(&self) -> laravel::Result<()> {
        let client = self.client().await?;

        quick(client.ping()).await?;

        Ok(())
    }

    async fn ensure_network(&self, network: NetworkCreateRequest) -> laravel::Result<()> {
        let client = self.client().await?;

        match quick(client.inspect_network(&network.name, None)).await {
            Ok(_) => Ok(()),
            Err(error) if is_not_found(&error) => {
                quick(client.create_network(network)).await?;
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    async fn pull_image(&self, image: &str, progress: &(dyn Fn(String) + Send + Sync)) -> laravel::Result<()> {
        let client = self.client().await?;
        let options = CreateImageOptions {
            from_image: Some(image.to_owned()),
            ..Default::default()
        };

        let mut pulls = client.create_image(Some(options), None, None);
        let mut last = String::new();

        while let Some(info) = pulls.next().await {
            let info = info.map_err(docker_error)?;
            let message = match (info.id, info.status) {
                (Some(layer), Some(status)) => format!("{layer}: {status}"),
                (None, Some(status)) => status,
                _ => continue,
            };

            if message != last && !message.ends_with("Downloading") && !message.ends_with("Extracting") {
                progress(message.clone());
                last = message;
            }
        }

        Ok(())
    }

    async fn create_container(&self, name: &str, config: ContainerCreateBody) -> laravel::Result<String> {
        let client = self.client().await?;
        let options = CreateContainerOptions {
            name: Some(name.to_owned()),
            ..Default::default()
        };

        Ok(quick(client.create_container(Some(options), config)).await?.id)
    }

    async fn remove_container(&self, name: &str) -> laravel::Result<()> {
        let client = self.client().await?;
        let options = RemoveContainerOptions {
            force: true,
            ..Default::default()
        };

        ignore_missing(quick(client.remove_container(name, Some(options))).await)
    }

    async fn start_container(&self, name: &str) -> laravel::Result<()> {
        let client = self.client().await?;

        quick(client.start_container(name, None)).await?;

        Ok(())
    }

    async fn stop_container(&self, name: &str, timeout: Duration) -> laravel::Result<()> {
        let client = self.client().await?;
        let options = StopContainerOptions {
            t: Some(timeout.as_secs().try_into().unwrap_or(i32::MAX)),
            signal: None,
        };

        let stop = client.stop_container(name, Some(options));
        let result = tokio::time::timeout(timeout + CONTROL_TIMEOUT, stop)
            .await
            .map_err(|_| RuntimeError::NodeOffline)?
            .map_err(docker_error);

        ignore_missing(result.map(|_| ()))
    }

    async fn kill_container(&self, name: &str) -> laravel::Result<()> {
        let client = self.client().await?;
        let options = KillContainerOptions {
            signal: "SIGKILL".into(),
        };

        match quick(client.kill_container(name, Some(options))).await {
            Err(error) if is_conflict(&error) => Ok(()),
            result => ignore_missing(result),
        }
    }

    async fn inspect_container(&self, name: &str) -> laravel::Result<Option<ContainerInfo>> {
        let client = self.client().await?;

        let container = match quick(client.inspect_container(name, None)).await {
            Ok(container) => container,
            Err(error) if is_not_found(&error) => return Ok(None),
            Err(error) => return Err(error),
        };
        let state = container.state.unwrap_or_default();

        Ok(Some(ContainerInfo {
            running: state.running.unwrap_or(false),
            restarting: state.restarting.unwrap_or(false),
            oom_killed: state.oom_killed.unwrap_or(false),
            exit_code: state.exit_code,
            started_at: state.started_at.filter(|at| !at.starts_with("0001-")),
        }))
    }

    async fn container_stats(&self, name: &str) -> laravel::Result<Option<ContainerUsage>> {
        let client = self.client().await?;
        let options = StatsOptions {
            stream: false,
            one_shot: false,
        };

        let mut stats = client.stats(name, Some(options));
        let sample = match tokio::time::timeout(CONTROL_TIMEOUT, stats.next()).await {
            Ok(Some(Ok(sample))) => sample,
            Ok(Some(Err(error))) => {
                let error = docker_error(error);
                return if is_not_found(&error) { Ok(None) } else { Err(error) };
            }
            Ok(None) => return Ok(None),
            Err(_) => return Err(RuntimeError::NodeOffline.into()),
        };

        Ok(usage(&sample))
    }

    async fn stream_stats(
        &self,
        name: &str,
    ) -> laravel::Result<Option<BoxStream<'static, laravel::Result<ContainerUsage>>>> {
        let client = self.client().await?;
        let options = StatsOptions {
            stream: true,
            one_shot: false,
        };

        let samples = client
            .stats(name, Some(options))
            .map_err(docker_error)
            .try_filter_map(|sample| futures::future::ready(Ok(usage(&sample))));

        Ok(Some(samples.boxed()))
    }

    async fn write_stdin(&self, name: &str, line: &str) -> laravel::Result<()> {
        let client = self.client().await?;
        let options = AttachContainerOptions {
            stdin: true,
            stream: true,
            ..Default::default()
        };

        let mut attached = quick(client.attach_container(name, Some(options))).await?;
        let line = format!("{line}\n");

        attached.input.write_all(line.as_bytes()).await?;
        attached.input.flush().await?;
        attached.input.shutdown().await.ok();

        Ok(())
    }

    async fn exec(&self, name: &str, command: Vec<String>) -> laravel::Result<()> {
        let client = self.client().await?;
        let config = ExecConfig {
            cmd: Some(command),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            privileged: Some(false),
            ..Default::default()
        };

        let exec = quick(client.create_exec(name, config)).await?;
        let started = quick(client.start_exec(&exec.id, None::<StartExecOptions>)).await?;

        if let StartExecResults::Attached { mut output, .. } = started {
            let drain = async { while output.next().await.is_some() {} };
            tokio::time::timeout(CONTROL_TIMEOUT, drain).await.ok();
        }

        Ok(())
    }

    async fn logs(&self, name: &str, tail: usize, since: Option<i64>) -> laravel::Result<Vec<String>> {
        let client = self.client().await?;
        let options = LogsOptions {
            stdout: true,
            stderr: true,
            since: since.map_or(0, |since| since.try_into().unwrap_or(i32::MAX)),
            tail: tail.to_string(),
            ..Default::default()
        };

        let output = client
            .logs(name, Some(options))
            .map_err(docker_error)
            .try_collect::<Vec<_>>();

        match tokio::time::timeout(CONTROL_TIMEOUT, output).await {
            Ok(Ok(output)) => Ok(output.iter().flat_map(lines).collect()),
            Ok(Err(error)) if is_not_found(&error) => Ok(Vec::new()),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(RuntimeError::NodeOffline.into()),
        }
    }

    async fn follow_logs(
        &self,
        name: &str,
        since: Option<i64>,
    ) -> laravel::Result<BoxStream<'static, laravel::Result<String>>> {
        let client = self.client().await?;

        // Attaching is established before it returns, so no line printed after this call is
        // missed; a logs request would only start once the stream is first polled...
        let output = match since {
            None => {
                let options = AttachContainerOptions {
                    stdout: true,
                    stderr: true,
                    stream: true,
                    ..Default::default()
                };
                quick(client.attach_container(name, Some(options))).await?.output
            }
            Some(since) => {
                let options = LogsOptions {
                    follow: true,
                    stdout: true,
                    stderr: true,
                    since: since.try_into().unwrap_or(i32::MAX),
                    tail: "all".into(),
                    ..Default::default()
                };
                client.logs(name, Some(options)).boxed()
            }
        };

        let lines = output
            .map_err(docker_error)
            .map_ok(|output| futures::stream::iter(lines(&output).into_iter().map(Ok)))
            .try_flatten();

        Ok(lines.boxed())
    }
}

fn lines(output: &LogOutput) -> Vec<String> {
    String::from_utf8_lossy(output.as_ref())
        .lines()
        .map(|line| line.trim_end_matches('\r').to_owned())
        .collect()
}

fn usage(sample: &ContainerStatsResponse) -> Option<ContainerUsage> {
    let cpu = sample.cpu_stats.as_ref()?;
    let previous = sample.precpu_stats.as_ref();
    let total = |stats: Option<&bollard::models::ContainerCpuStats>| {
        stats
            .and_then(|stats| stats.cpu_usage.as_ref())
            .and_then(|usage| usage.total_usage)
            .unwrap_or(0)
    };
    let system = |stats: Option<&bollard::models::ContainerCpuStats>| {
        stats.and_then(|stats| stats.system_cpu_usage).unwrap_or(0)
    };

    let cpu_delta = total(Some(cpu)).saturating_sub(total(previous)) as f64;
    let system_delta = system(Some(cpu)).saturating_sub(system(previous)) as f64;
    let cpus = f64::from(cpu.online_cpus.unwrap_or(1).max(1));
    let cpu_percent = if system_delta > 0.0 {
        cpu_delta / system_delta * cpus * 100.0
    } else {
        0.0
    };

    let memory = sample.memory_stats.as_ref()?;
    let cache = memory
        .stats
        .as_ref()
        .and_then(|stats| stats.get("inactive_file").or_else(|| stats.get("cache")))
        .copied()
        .unwrap_or(0);

    let networks = sample.networks.iter().flat_map(|networks| networks.values());
    let (network_rx_bytes, network_tx_bytes) = networks.fold((0, 0), |(rx, tx), network| {
        (rx + network.rx_bytes.unwrap_or(0), tx + network.tx_bytes.unwrap_or(0))
    });

    Some(ContainerUsage {
        cpu_percent,
        memory_bytes: memory.usage.unwrap_or(0).saturating_sub(cache),
        network_rx_bytes,
        network_tx_bytes,
    })
}

async fn quick<T>(call: impl Future<Output = Result<T, BollardError>>) -> laravel::Result<T> {
    match tokio::time::timeout(CONTROL_TIMEOUT, call).await {
        Ok(result) => result.map_err(docker_error),
        Err(_) => Err(RuntimeError::NodeOffline.into()),
    }
}

fn ignore_missing(result: laravel::Result<()>) -> laravel::Result<()> {
    match result {
        Err(error) if is_not_found(&error) => Ok(()),
        result => result,
    }
}

pub(crate) fn is_not_found(error: &laravel::Error) -> bool {
    matches!(
        error.downcast_ref::<RuntimeError>(),
        Some(RuntimeError::Docker { status: Some(404), .. })
    )
}

fn is_conflict(error: &laravel::Error) -> bool {
    matches!(
        error.downcast_ref::<RuntimeError>(),
        Some(RuntimeError::Docker { status: Some(409), .. })
    )
}

fn offline(error: BollardError) -> laravel::Error {
    tracing::warn!(%error, "the Docker Engine is unreachable");

    RuntimeError::NodeOffline.into()
}

fn docker_error(error: BollardError) -> laravel::Error {
    match error {
        BollardError::DockerResponseServerError { status_code, message } => RuntimeError::Docker {
            status: Some(status_code),
            message,
        }
        .into(),
        BollardError::DockerStreamError { error } => RuntimeError::Docker {
            status: None,
            message: error,
        }
        .into(),
        BollardError::DockerContainerWaitError { error, code } => RuntimeError::Docker {
            status: None,
            message: format!("{error} (exit code {code})"),
        }
        .into(),
        BollardError::JsonDataError { message, .. } => RuntimeError::Docker { status: None, message }.into(),
        BollardError::JsonSerdeError { err } => RuntimeError::Docker {
            status: None,
            message: err.to_string(),
        }
        .into(),
        error => offline(error),
    }
}
