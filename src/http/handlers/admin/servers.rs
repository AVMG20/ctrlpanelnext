use laravel::inertia::{self, Page, props};

use crate::models::Server;

pub async fn index() -> laravel::Result<Page> {
    let servers = Server::query().order_by(Server::id).get().await?;

    Ok(inertia::render("Admin/Servers/Index", props! { servers }))
}
