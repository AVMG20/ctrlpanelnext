//! The host port pool. `network` sets the address new ports bind to.

pub mod network;

use std::net::IpAddr;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{AdminPolicy, Allocation, Setting};
use crate::runtime::allocations;
use crate::settings::Network;

/// The most ports one range may add, so a typo can't insert millions of rows.
const MAX_RANGE: u32 = 5_000;

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct NewRange {
    #[validate(required)]
    pub ip: IpAddr,
    #[validate(required, between(1024, 65535))]
    pub start: u16,
    #[validate(required, between(1024, 65535), gte(start))]
    pub end: u16,
}

pub async fn index() -> laravel::Result<Page> {
    let allocations = Allocation::query()
        .with(Allocation::server)
        .order_by(Allocation::ip)
        .order_by(Allocation::port)
        .get()
        .await?
        .iter()
        .map(AllocationRow::from)
        .collect::<Vec<_>>();
    let network = Setting::get::<Network>().await?;

    Ok(inertia::render(
        "Admin/Allocations/Index",
        props! { allocations, network },
    ))
}

pub async fn store(Valid(input): Valid<NewRange>) -> laravel::Result<Redirect> {
    let ip = input.ip;

    if u32::from(input.end) - u32::from(input.start) + 1 > MAX_RANGE {
        invalid!(end => format!("Add at most {MAX_RANGE} ports at a time."));
    }

    allocations::add_range(ip, input.start, input.end).await?;
    inertia::flash("success", format!("Added ports {}–{} on {ip}.", input.start, input.end))?;

    Ok(Redirect::back())
}

pub async fn destroy(allocation: Allocation) -> laravel::Result<Redirect> {
    if allocation.server_id.is_some() {
        inertia::flash(
            "error",
            "A server holds this port. It's freed when the server is deleted.",
        )?;
        return Ok(Redirect::back());
    }

    allocations::remove_free(&[allocation.id]).await?;
    inertia::flash("success", format!("Removed port {}.", allocation.port))?;

    Ok(Redirect::back())
}

#[derive(Serialize)]
struct AllocationRow {
    id: u64,
    ip: String,
    port: u16,
    is_primary: bool,
    server: Option<AssignedServer>,
}

#[derive(Serialize)]
struct AssignedServer {
    uuid: String,
    name: String,
}

impl From<&Allocation> for AllocationRow {
    fn from(allocation: &Allocation) -> Self {
        Self {
            id: allocation.id,
            ip: allocation.ip.to_string(),
            port: allocation.port,
            is_primary: allocation.is_primary,
            server: allocation.server.as_ref().map(|server| AssignedServer {
                uuid: server.uuid.to_string(),
                name: server.name.clone(),
            }),
        }
    }
}
