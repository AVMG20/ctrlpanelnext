mod support;

use app::models::{Server, ServerStat};
use app::realtime::Hub;
use app::runtime::stats::{self, Samples};
use app::runtime::{ContainerUsage, live, spec};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::FakeDocker;

const MINUTE_MS: i64 = 60_000;

fn usage(cpu_percent: f64, memory_bytes: u64, network_rx_bytes: u64) -> Option<ContainerUsage> {
    Some(ContainerUsage {
        cpu_percent,
        memory_bytes,
        network_rx_bytes,
        network_tx_bytes: 0,
    })
}

#[laravel::test]
async fn samples_keep_an_hour_and_turn_traffic_totals_into_rates(_app: Application) -> laravel::Result<()> {
    let server = Server::factory().active().create().await?;
    let samples = Samples::default();
    let start = 1_800_000_000_000;

    samples.record(server.id, usage(10.0, 100, 1_000), 0, start);
    let second = samples.record(server.id, usage(20.0, 200, 3_000), 0, start + 2_000);
    assert_eq!(second.network_rx, 1_000, "2000 bytes over two seconds");

    let restarted = samples.record(server.id, usage(5.0, 50, 10), 0, start + 3_000);
    assert_eq!(restarted.network_rx, 0, "a restarted container's totals start over");

    samples.record(server.id, usage(1.0, 10, 20), 0, start + 61 * MINUTE_MS);

    let history = samples.history(&server).await?;
    assert_eq!(history.len(), 1, "samples older than an hour are dropped");
    assert_eq!(history[0].at, start + 61 * MINUTE_MS);

    Ok(())
}

#[laravel::test]
async fn finished_minutes_are_saved_with_averages_and_peaks(_app: Application) -> laravel::Result<()> {
    let server = Server::factory().active().create().await?;
    let samples = Samples::default();
    let minute = (laravel::now().timestamp().as_millisecond() / MINUTE_MS - 3) * MINUTE_MS;

    samples.record(server.id, usage(10.0, 1_000, 0), 5_000, minute + 1_000);
    samples.record(server.id, usage(90.0, 3_000, 0), 5_000, minute + 30_000);
    samples.record(server.id, usage(1.0, 10, 0), 5_000, minute + MINUTE_MS + 1_000);

    assert_eq!(samples.flush().await?, 2);

    let saved = ServerStat::query().order_by(ServerStat::recorded_at).get().await?;
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0].recorded_at.as_second(), minute / 1000);
    assert_eq!(saved[0].cpu_percent, 50.0);
    assert_eq!(saved[0].cpu_percent_max, 90.0);
    assert_eq!(saved[0].memory_bytes, 2_000);
    assert_eq!(saved[0].memory_bytes_max, 3_000);
    assert_eq!(saved[0].disk_bytes, 5_000);
    assert_eq!(samples.flush().await?, 0, "each minute is saved once");

    Ok(())
}

#[laravel::test]
async fn a_restarted_panel_reads_the_last_hour_back(_app: Application) -> laravel::Result<()> {
    let server = Server::factory().active().create().await?;
    let now = laravel::now().timestamp().as_second();
    for (minutes_ago, cpu) in [(90, 1.0), (30, 20.0), (10, 40.0)] {
        create!(ServerStat {
            server_id: server.id,
            recorded_at: Timestamp::from_second(now - minutes_ago * 60).unwrap(),
            cpu_percent: cpu,
            cpu_percent_max: cpu * 2.0,
            memory_bytes: 100_i64,
            memory_bytes_max: 100_i64,
            disk_bytes: 0_i64,
            network_rx_bytes: 0_i64,
            network_tx_bytes: 0_i64,
        })
        .await?;
    }

    let history = Samples::default().history(&server).await?;

    assert_eq!(
        history.iter().map(|sample| sample.cpu_percent).collect::<Vec<_>>(),
        [40.0, 80.0],
        "the last hour's minutes, by their peaks"
    );

    Ok(())
}

#[laravel::test]
async fn the_tick_samples_servers_nobody_watches(app: Application) -> laravel::Result<()> {
    support::scratch_storage().await?;
    let docker = FakeDocker::install(&app);
    let quiet = Server::factory().active().create().await?;
    let watched = Server::factory().active().create().await?;
    docker.put_running(&spec::container_name(&quiet));
    docker.put_running(&spec::container_name(&watched));

    let hub = laravel::resolve::<Hub>().await?;
    let _viewer = hub.join(&live::topic_key(&watched), |_| {});

    app.tick("sample-server-stats").await?;

    let samples = laravel::resolve::<Samples>().await?;
    let quiet_history = samples.history(&quiet).await?;
    assert_eq!(quiet_history.len(), 1);
    assert_eq!(quiet_history[0].cpu_percent, 42.0);
    assert!(
        samples.history(&watched).await?.is_empty(),
        "watched servers are sampled every second by their live task instead"
    );

    Ok(())
}

#[laravel::test]
async fn minutes_older_than_two_weeks_are_pruned(_app: Application) -> laravel::Result<()> {
    let server = Server::factory().active().create().await?;
    let now = laravel::now().timestamp().as_second();
    for days_ago in [15, 13] {
        create!(ServerStat {
            server_id: server.id,
            recorded_at: Timestamp::from_second(now - days_ago * 86_400).unwrap(),
            cpu_percent: 1.0,
            cpu_percent_max: 1.0,
            memory_bytes: 1_i64,
            memory_bytes_max: 1_i64,
            disk_bytes: 0_i64,
            network_rx_bytes: 0_i64,
            network_tx_bytes: 0_i64,
        })
        .await?;
    }

    stats::prune().await?;

    let left = ServerStat::query().get().await?;
    assert_eq!(left.len(), 1);
    assert!(left[0].recorded_at.as_second() > now - 14 * 86_400);

    Ok(())
}
