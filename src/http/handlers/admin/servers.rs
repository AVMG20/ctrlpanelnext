use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::billing::Credits;
use crate::models::{Server, ServerStatus};

pub async fn index() -> laravel::Result<Page> {
    let servers = Server::query()
        .with((Server::user, Server::product, Server::game_template))
        .order_by(Server::created_at.desc())
        .order_by(Server::id.desc())
        .get()
        .await?
        .iter()
        .map(ServerRow::from)
        .collect::<Vec<_>>();

    Ok(inertia::render("Admin/Servers/Index", props! { servers }))
}

#[derive(Serialize)]
struct ServerRow {
    uuid: String,
    name: String,
    game: String,
    plan: Option<String>,
    owner: Owner,
    status: ServerStatus,
    price_per_month: Credits,
    price_per_month_formatted: String,
    created_at: Timestamp,
}

#[derive(Serialize)]
struct Owner {
    id: u64,
    name: String,
    email: String,
}

impl From<&Server> for ServerRow {
    fn from(server: &Server) -> Self {
        Self {
            uuid: server.uuid.to_string(),
            name: server.name.clone(),
            game: server.game_template.name.clone(),
            plan: server.product.as_ref().map(|product| product.name.clone()),
            owner: Owner {
                id: server.user.id,
                name: server.user.name.clone(),
                email: server.user.email.clone(),
            },
            status: server.status,
            price_per_month: server.price_per_month,
            price_per_month_formatted: server.price_per_month.formatted(),
            created_at: server.created_at,
        }
    }
}
