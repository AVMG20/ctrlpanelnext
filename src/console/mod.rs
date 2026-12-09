mod billing;
mod inspire;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();

    schedule
        .call(run_billing)
        .name("billing")
        .every_minute()
        .without_overlapping()
        .on_one_runner();
}

/// Prepaid hours fall due at any minute, so billing runs every minute to stop unpaid servers
/// promptly...
pub async fn run_billing() -> laravel::Result<()> {
    crate::billing::run().await?;

    Ok(())
}
