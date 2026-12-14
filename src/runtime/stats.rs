//! Resource history. The app samples every active server itself: every ten seconds from the
//! `sample-server-stats` tick while nobody watches, and every second from the server's live task
//! (`runtime::live`) while its page is open. The last hour stays in memory, so a page shows full
//! charts as soon as it connects; each minute is also saved as an average to `server_stats`, kept
//! for two weeks, and read back when the process restarts with nothing in memory.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use futures::StreamExt;
use laravel::container::singleton;
use laravel::model::row;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Serialize, Serializer};

use crate::models::{Server, ServerStat, ServerStatus};
use crate::realtime::Hub;
use crate::runtime::{self, ContainerUsage, Docker, disk, live, spec};

/// How much history the server page shows.
pub const WINDOW_SECONDS: i64 = 60 * 60;
/// How long minute averages are kept.
pub const KEEP_DAYS: i64 = 14;
/// Servers sampled at once by the tick.
const CONCURRENCY: usize = 8;

/// One reading. Serialized compactly as `[at_ms, cpu_percent, memory_bytes, rx_per_s, tx_per_s]`,
/// since a page receives up to an hour of them at once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// Unix milliseconds.
    pub at: i64,
    /// 100 is one full core.
    pub cpu_percent: f64,
    pub memory_bytes: u64,
    /// Bytes per second.
    pub network_rx: u64,
    pub network_tx: u64,
}

impl Serialize for Sample {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let cpu = (self.cpu_percent * 10.0).round() / 10.0;

        (self.at, cpu, self.memory_bytes, self.network_rx, self.network_tx).serialize(serializer)
    }
}

/// Every server's recent samples and the minute being averaged.
#[derive(Default)]
pub struct Samples {
    servers: Mutex<HashMap<u64, Series>>,
}

#[singleton]
async fn samples() -> laravel::Result<Samples> {
    Ok(Samples::default())
}

#[derive(Default)]
struct Series {
    recent: VecDeque<Sample>,
    /// Whether the saved minutes of the last hour were read back yet.
    loaded: bool,
    /// The network totals of the previous reading and when it was taken, for rates.
    totals: Option<(i64, u64, u64)>,
    minute: Option<Minute>,
    finished: Vec<Minute>,
}

#[derive(Clone, Copy, Debug)]
struct Minute {
    /// Unix seconds at the start of the minute.
    start: i64,
    count: u32,
    cpu: f64,
    cpu_max: f64,
    memory: u128,
    memory_max: u64,
    rx: u128,
    tx: u128,
    disk: u64,
}

impl Samples {
    /// Records a reading taken at `at` (Unix milliseconds); `None` is a server that isn't running.
    pub fn record(&self, server_id: u64, usage: Option<ContainerUsage>, disk_bytes: u64, at: i64) -> Sample {
        let mut servers = self.servers.lock().expect("samples lock");
        let series = servers.entry(server_id).or_default();

        let usage = usage.unwrap_or_default();
        let (network_rx, network_tx) = match series.totals {
            Some((then, rx, tx)) if at > then && usage.network_rx_bytes >= rx && usage.network_tx_bytes >= tx => {
                let seconds = (at - then) as f64 / 1000.0;
                (
                    ((usage.network_rx_bytes - rx) as f64 / seconds).round() as u64,
                    ((usage.network_tx_bytes - tx) as f64 / seconds).round() as u64,
                )
            }
            _ => (0, 0),
        };
        series.totals = Some((at, usage.network_rx_bytes, usage.network_tx_bytes));

        let sample = Sample {
            at,
            cpu_percent: usage.cpu_percent.max(0.0),
            memory_bytes: usage.memory_bytes,
            network_rx,
            network_tx,
        };

        series.recent.push_back(sample);
        while series
            .recent
            .front()
            .is_some_and(|oldest| oldest.at < at - WINDOW_SECONDS * 1000)
        {
            series.recent.pop_front();
        }

        let start = at.div_euclid(60_000) * 60;
        let minute = match series.minute.take() {
            Some(minute) if minute.start == start => minute,
            Some(finished) => {
                series.finished.push(finished);
                Minute::new(start)
            }
            None => Minute::new(start),
        };
        series.minute = Some(minute.add(&sample, disk_bytes));

        sample
    }

    /// The last hour of a server's samples, oldest first, reading saved minutes back when this
    /// process hasn't sampled that far yet (after a restart).
    pub async fn history(&self, server: &Server) -> laravel::Result<Vec<Sample>> {
        let loaded = self
            .servers
            .lock()
            .expect("samples lock")
            .get(&server.id)
            .is_some_and(|series| series.loaded);

        if !loaded {
            let since = laravel::now().timestamp().minus(WINDOW_SECONDS.seconds());
            let saved = ServerStat::query()
                .filter(ServerStat::server_id.eq(server.id) & ServerStat::recorded_at.ge(since))
                .order_by(ServerStat::recorded_at)
                .get()
                .await?;

            let mut servers = self.servers.lock().expect("samples lock");
            let series = servers.entry(server.id).or_default();
            if !series.loaded {
                let first = series.recent.front().map_or(i64::MAX, |sample| sample.at);
                let older = saved
                    .iter()
                    .map(Sample::from)
                    .filter(|sample| sample.at < first)
                    .collect::<Vec<_>>();
                for sample in older.into_iter().rev() {
                    series.recent.push_front(sample);
                }
                series.loaded = true;
            }
        }

        let servers = self.servers.lock().expect("samples lock");

        Ok(servers
            .get(&server.id)
            .map(|series| series.recent.iter().copied().collect())
            .unwrap_or_default())
    }

    /// Saves every finished minute.
    pub async fn flush(&self) -> laravel::Result<u64> {
        let finished: Vec<(u64, Minute)> = {
            let mut servers = self.servers.lock().expect("samples lock");
            let now = laravel::now().timestamp().as_second().div_euclid(60) * 60;

            servers
                .iter_mut()
                .flat_map(|(id, series)| {
                    // A server that stopped being sampled never starts a new minute itself...
                    if series.minute.is_some_and(|minute| minute.start < now) {
                        series.finished.extend(series.minute.take());
                    }
                    series
                        .finished
                        .drain(..)
                        .map(|minute| (*id, minute))
                        .collect::<Vec<_>>()
                })
                .collect()
        };

        if finished.is_empty() {
            return Ok(0);
        }

        let rows = finished.into_iter().filter_map(|(server_id, minute)| {
            let count = f64::from(minute.count.max(1));
            let average = |total: u128| (total / u128::from(minute.count.max(1))) as i64;

            Some(row!(ServerStat {
                server_id: server_id,
                recorded_at: Timestamp::from_second(minute.start).ok()?,
                cpu_percent: minute.cpu / count,
                cpu_percent_max: minute.cpu_max,
                memory_bytes: average(minute.memory),
                memory_bytes_max: minute.memory_max as i64,
                disk_bytes: minute.disk as i64,
                network_rx_bytes: average(minute.rx),
                network_tx_bytes: average(minute.tx),
            }))
        });

        ServerStat::insert(rows.collect::<Vec<_>>()).await
    }

    /// Forgets a server's samples, such as once it's gone.
    pub fn forget(&self, server_id: u64) {
        self.servers.lock().expect("samples lock").remove(&server_id);
    }
}

impl Minute {
    fn new(start: i64) -> Self {
        Self {
            start,
            count: 0,
            cpu: 0.0,
            cpu_max: 0.0,
            memory: 0,
            memory_max: 0,
            rx: 0,
            tx: 0,
            disk: 0,
        }
    }

    fn add(mut self, sample: &Sample, disk: u64) -> Self {
        self.count += 1;
        self.cpu += sample.cpu_percent;
        self.cpu_max = self.cpu_max.max(sample.cpu_percent);
        self.memory += u128::from(sample.memory_bytes);
        self.memory_max = self.memory_max.max(sample.memory_bytes);
        self.rx += u128::from(sample.network_rx);
        self.tx += u128::from(sample.network_tx);
        self.disk = disk;
        self
    }
}

/// A saved minute as a point on the page's charts: its peaks, so spikes survive a restart.
impl From<&ServerStat> for Sample {
    fn from(stat: &ServerStat) -> Self {
        Self {
            at: (stat.recorded_at.as_second() + 30) * 1000,
            cpu_percent: stat.cpu_percent_max.max(stat.cpu_percent),
            memory_bytes: stat.memory_bytes_max.max(stat.memory_bytes).max(0) as u64,
            network_rx: stat.network_rx_bytes.max(0) as u64,
            network_tx: stat.network_tx_bytes.max(0) as u64,
        }
    }
}

/// The `sample-server-stats` tick: samples every active server nobody is watching (watched ones
/// are sampled every second by their live task), then saves the finished minutes.
pub async fn sample(samples: Inject<Samples>, hub: Inject<Hub>) -> laravel::Result<()> {
    let servers = Server::query()
        .filter(Server::status.eq(ServerStatus::Active))
        .get()
        .await?;
    let docker = laravel::resolve::<dyn Docker>().await?;
    let unwatched = servers
        .into_iter()
        .filter(|server| hub.topic(&live::topic_key(server)).is_none());

    futures::stream::iter(unwatched)
        .for_each_concurrent(CONCURRENCY, |server| {
            let docker = &docker;
            let samples = &samples;
            async move {
                let usage = match docker.container_stats(&spec::container_name(&server)).await {
                    Ok(usage) => usage,
                    Err(error) if runtime::is_offline(&error) => return,
                    Err(error) => {
                        laravel::report(error);
                        return;
                    }
                };
                let disk = disk::current_usage(&server).await.unwrap_or_default();

                samples.record(server.id, usage, disk, now_ms());
            }
        })
        .await;

    samples.flush().await?;

    Ok(())
}

/// Deletes minute averages older than two weeks. Scheduled hourly.
pub async fn prune() -> laravel::Result<()> {
    let before = laravel::now().timestamp().minus(KEEP_DAYS.days());

    ServerStat::query()
        .filter(ServerStat::recorded_at.lt(before))
        .delete()
        .await?;

    Ok(())
}

pub fn now_ms() -> i64 {
    laravel::now().timestamp().as_millisecond()
}
