//! Money and billing: the `Credits` type, product pricing, the credit ledger, and the prepaid
//! hourly billing engine.
//!
//! Credits are integer thousandths of a credit everywhere (balances, prices, and the ledger), and
//! a billing month is 730 hours. Servers are billed an hour in advance: [`start`] charges the
//! first hour at purchase, the scheduled [`run`] settles each following hour, and [`cancel`]
//! refunds what is left. Billing only changes stored state and emits the events in
//! `crate::events` (`ServerSuspended`, `ServerUnsuspended`, `ServerCancelled`,
//! `ServerTerminated`); the runtime reacts to them.

mod balance;
mod credits;
pub mod ledger;
pub mod pricing;
mod run;
mod servers;

pub use balance::{add_credits, adjust, can_afford, monthly_burn, required_balance, runs_out_at, runway_seconds};
pub use credits::Credits;
pub use run::{Summary, run};
pub use servers::{
    BILLABLE, CancellationPreview, Settled, cancel, preview_cancellation, resume_suspended, settle, start, suspend,
    terminate, termination_due, unsuspend,
};
