//! The customer's servers. `show` is the console; each other tab of the server page is its own
//! sub-resource module.

pub mod backups;
pub mod files;
pub mod network;
pub mod settings;
pub mod startup;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{GameTemplate, Product, Server, ServerPolicy, ServerStatus, User};

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let servers = user
        .servers()
        .filter(Server::status.ne(ServerStatus::Deleting))
        .with((Server::game_template, Server::product))
        .order_by(Server::created_at.desc())
        .order_by(Server::id.desc())
        .get()
        .await?
        .iter()
        .map(ServerSummary::from)
        .collect::<Vec<_>>();

    Ok(inertia::render("Servers/Index", props! { servers }))
}

pub async fn show(user: Authenticated<User>, server: Server) -> laravel::Result<Page> {
    render(&user, server, "Server/Console").await
}

/// Renders one tab of a server's page, after checking the user may see the server.
pub async fn render(user: &User, server: Server, component: &str) -> laravel::Result<Page> {
    user.authorize(ServerPolicy::view, &server).await?;

    let server = ServerSummary::load(server).await?;

    Ok(inertia::render(component, props! { server }))
}

/// A server as lists and the server page header show it.
#[derive(Serialize)]
pub struct ServerSummary {
    pub uuid: String,
    pub name: String,
    pub status: ServerStatus,
    pub game: String,
    pub product: String,
    pub memory_mb: u32,
    pub cpu_percent: u32,
    pub disk_mb: u32,
}

impl ServerSummary {
    async fn load(server: Server) -> laravel::Result<Self> {
        let game = GameTemplate::find_or_fail(server.game_template_id).await?;
        let product = match server.product_id {
            Some(id) => Product::find(id).await?,
            None => None,
        };

        Ok(Self::new(&server, &game.name, product.as_ref()))
    }

    fn new(server: &Server, game: &str, product: Option<&Product>) -> Self {
        Self {
            uuid: server.uuid.to_string(),
            name: server.name.clone(),
            status: server.status,
            game: game.to_owned(),
            product: product.map(|product| product.name.clone()).unwrap_or_default(),
            memory_mb: server.limits.memory_mb,
            cpu_percent: server.limits.cpu_percent,
            disk_mb: server.limits.disk_mb,
        }
    }
}

impl From<&Server> for ServerSummary {
    fn from(server: &Server) -> Self {
        Self::new(server, &server.game_template.name, server.product.as_ref())
    }
}
