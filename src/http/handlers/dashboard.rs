use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::billing::Credits;
use crate::models::{Server, ServerStatus, User};

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let servers = user
        .servers()
        .filter(Server::status.is_not_in([
            ServerStatus::Cancelled,
            ServerStatus::Deleting,
            ServerStatus::Terminated,
        ]))
        .get()
        .await?;

    let active = servers.iter().filter(|server| server.status == ServerStatus::Active);
    let monthly_spend: Credits = active.clone().map(|server| server.price_per_month).sum();

    Ok(inertia::render(
        "Dashboard",
        props! {
            stats => json!({
                "servers": servers.len(),
                "active_servers": active.count(),
                "balance_formatted": user.balance.formatted(),
                "monthly_spend_formatted": monthly_spend.formatted(),
            }),
        },
    ))
}
