//! Demo data for an empty database. Every seeder is idempotent, so `laravel db:seed` may run again
//! to refresh the demo catalog without duplicating rows.

mod allocations;
mod catalog;
mod games;
mod users;

use laravel::db::seeder;

pub use allocations::allocations;
pub use catalog::catalog;
pub use users::users;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    users().await?;
    catalog().await?;
    allocations().await?;

    Ok(())
}
