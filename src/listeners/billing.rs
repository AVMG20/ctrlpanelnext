//! How billing's lifecycle events reach the Docker runtime and the catalog. Billing has already
//! committed its change, so a runtime that can't take the work right now is reported rather than
//! failing it.

use laravel::db::{col, values};
use laravel::event::{Event, listener};

use crate::events::{ServerCancelled, ServerSuspended, ServerTerminated};
use crate::models::{Product, Server};
use crate::runtime::{self, PowerAction};

/// A suspended server stops; it starts again only when its owner starts it.
#[listener]
pub async fn stop_suspended_server(event: Event<ServerSuspended>) -> laravel::Result<()> {
    if let Some(server) = Server::find(event.server_id).await?
        && let Err(error) = runtime::power(&server, PowerAction::Stop).await
    {
        laravel::report(error);
    }

    Ok(())
}

#[listener]
pub async fn remove_cancelled_server(event: Event<ServerCancelled>) -> laravel::Result<()> {
    end(event.server_id).await
}

#[listener]
pub async fn remove_terminated_server(event: Event<ServerTerminated>) -> laravel::Result<()> {
    end(event.server_id).await
}

/// Removes an ended server's container and data, and returns its plan to limited stock.
async fn end(server_id: u64) -> laravel::Result<()> {
    let Some(server) = Server::find(server_id).await? else {
        return Ok(());
    };

    if let Err(error) = runtime::remove(&server).await {
        laravel::report(error);
    }

    if let Some(product_id) = server.product_id {
        Product::query()
            .filter(Product::id.eq(product_id) & Product::stock.is_not_null())
            .update_values(values! { stock: col("stock") + 1 })
            .await?;
    }

    Ok(())
}
