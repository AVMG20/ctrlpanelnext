//! Notifications sent to customers by email and on their dashboard. Add each notification here
//! (or in a domain file next to this one) as a `#[notification]` impl with a `mail` method and a
//! `#[via(Database)] fn database(&self, user: &User) -> DatabaseMessage` method.

mod billing;
mod database;
mod servers;

pub use billing::{
    BillingMail, CreditsAdjusted, LowBalanceWarning, ServerSuspendedNotice, ServerTerminatedNotice, TerminationWarning,
};
pub use database::{Database, DatabaseMessage};
pub use servers::{BackupFailedNotice, RestoreFailedNotice};
