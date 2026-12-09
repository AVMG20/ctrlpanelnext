use laravel::console::{Console, command};

use crate::billing;

/// Settle due servers, resume or terminate suspended ones, and send billing warnings now.
#[command("billing:run")]
async fn run(console: &mut Console) -> laravel::Result<()> {
    let summary = billing::run().await?;

    console.table(
        [
            "Hours charged",
            "Suspended",
            "Resumed",
            "Terminated",
            "Termination warnings",
            "Low balance warnings",
        ],
        [[
            summary.hours_charged,
            summary.suspended,
            summary.resumed,
            summary.terminated,
            summary.termination_warnings,
            summary.low_balance_warnings,
        ]
        .map(|count| count.to_string())],
    );

    Ok(())
}
