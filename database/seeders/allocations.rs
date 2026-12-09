use std::net::IpAddr;

use laravel::db::seeder;
use laravel::model::row;

use crate::models::{Allocation, Setting};
use crate::settings::Network;

/// Fills the configured port range with free allocations.
#[seeder]
pub async fn allocations() -> laravel::Result<()> {
    let network = Setting::get::<Network>().await?;
    let ip: IpAddr = network.bind_ip.parse()?;

    let rows = (network.port_range_start..=network.port_range_end).map(|port| row!(Allocation { ip, port }));

    Allocation::upsert(rows, (Allocation::ip, Allocation::port), [Allocation::ip]).await?;

    Ok(())
}
