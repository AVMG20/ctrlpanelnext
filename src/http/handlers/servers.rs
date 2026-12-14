//! The customer's servers. `show` is the console; each other tab of the server page is its own
//! sub-resource module.

pub mod backups;
pub mod commands;
pub mod files;
pub mod live;
pub mod network;
pub mod power;
pub mod reinstalls;
pub mod settings;
pub mod startup;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{
    Allocation, GameTemplate, Product, Server, ServerPolicy, ServerStatus, Setting, SuspensionReason, User,
};

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let servers = user
        .servers()
        .filter(Server::status.is_not_in([
            ServerStatus::Cancelled,
            ServerStatus::Deleting,
            ServerStatus::Terminated,
        ]))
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
    pub suspension_reason: Option<SuspensionReason>,
    /// Where players connect (`host:port` of the primary allocation), on the server page only.
    pub address: Option<String>,
}

impl ServerSummary {
    pub async fn load(server: Server) -> laravel::Result<Self> {
        let game = GameTemplate::find_or_fail(server.game_template_id).await?;
        let product = match server.product_id {
            Some(id) => Product::find(id).await?,
            None => None,
        };
        let primary = server
            .allocations()
            .filter(Allocation::is_primary.eq(true))
            .first()
            .await?;
        let network = Setting::get::<crate::settings::Network>().await?;

        Ok(Self {
            address: primary
                .map(|allocation| format!("{}:{}", network::public_host(allocation.ip, &network), allocation.port)),
            ..Self::new(&server, &game.name, product.as_ref())
        })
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
            suspension_reason: server.suspension_reason,
            address: None,
        }
    }
}

impl From<&Server> for ServerSummary {
    fn from(server: &Server) -> Self {
        Self::new(server, &server.game_template.name, server.product.as_ref())
    }
}
