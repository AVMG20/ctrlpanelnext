//! Demo data for an empty database. Every seeder is idempotent, so `laravel db:seed` may run again
//! to refresh the demo catalog without duplicating rows.

mod allocations;
mod catalog;
mod demo;
mod games;
mod users;

use laravel::db::seeder;

pub use allocations::allocations;
pub use catalog::catalog;
pub use demo::demo;
pub use users::users;

use crate::config::demo::Demo;

/// In demo mode, the demo seed instead: the same catalog with customers and servers.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    if Demo::is_on() {
        return demo().await;
    }

    users().await?;
    catalog().await?;
    allocations().await?;

    Ok(())
}
