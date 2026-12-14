mod billing;
mod demo;
mod inspire;

use laravel::config::Config;
use laravel::schedule::{self, Schedule};

use crate::config::demo::Demo;
use crate::runtime;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    schedule.command("inspire").hourly();

    schedule
        .call(run_billing)
        .name("billing")
        .every_minute()
        .without_overlapping()
        .on_one_runner();

    schedule
        .call(runtime::disk::enforce_limits)
        .name("enforce-disk-limits")
        .every_five_minutes()
        .without_overlapping();

    schedule
        .call(runtime::stats::prune)
        .name("prune-server-stats")
        .hourly()
        .on_one_runner();

    if config.section::<Demo>().enabled {
        schedule
            .call(demo::reset)
            .name("reset-demo")
            .daily()
            .without_overlapping()
            .on_one_runner();
    }
}

/// Prepaid hours fall due at any minute, so billing runs every minute to stop unpaid servers
/// promptly...
pub async fn run_billing() -> laravel::Result<()> {
    crate::billing::run().await?;

    Ok(())
}
