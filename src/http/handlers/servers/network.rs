use std::net::IpAddr;

use laravel::inertia::Page;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::servers;
use crate::models::{Allocation, GameTemplate, PortProtocol, Server, Setting, User};
use crate::runtime::allocations;
use crate::settings::Network;

pub async fn show(user: Authenticated<User>, server: Server) -> laravel::Result<Page> {
    let network = Setting::get::<Network>().await?;
    let protocol = GameTemplate::find_or_fail(server.game_template_id).await?.protocol;
    let allocations = allocations::of(&server)
        .await?
        .iter()
        .map(|allocation| AllocationRow::new(allocation, &network, protocol))
        .collect::<Vec<_>>();
    let port_limit = server.limits.port_limit;

    Ok(servers::render(&user, server, "Server/Network")
        .await?
        .with("allocations", allocations)
        .with("port_limit", port_limit))
}

#[derive(Serialize)]
struct AllocationRow {
    /// What players type to connect: the public host and the port.
    address: String,
    ip: String,
    port: u16,
    is_primary: bool,
    /// The primary port carries the game's protocol; extra ports are open for both, as
    /// `runtime::spec` publishes them.
    protocol: PortProtocol,
}

impl AllocationRow {
    fn new(allocation: &Allocation, network: &Network, game_protocol: PortProtocol) -> Self {
        let host = public_host(allocation.ip, network);
        let host = if host.contains(':') { format!("[{host}]") } else { host };

        Self {
            address: format!("{host}:{}", allocation.port),
            ip: allocation.ip.to_string(),
            port: allocation.port,
            is_primary: allocation.is_primary,
            protocol: if allocation.is_primary {
                game_protocol
            } else {
                PortProtocol::TcpUdp
            },
        }
    }
}

/// The admin's public host, or the address the port binds to. A wildcard or loopback address
/// only works from this machine, which `localhost` says plainly.
pub fn public_host(ip: IpAddr, network: &Network) -> String {
    let host = network.public_host.trim();

    match host.parse::<IpAddr>() {
        Ok(address) if address.is_loopback() || address.is_unspecified() => local_or(ip),
        Ok(_) => host.to_owned(),
        Err(_) if host.is_empty() => local_or(ip),
        Err(_) => host.to_owned(),
    }
}

fn local_or(ip: IpAddr) -> String {
    if ip.is_loopback() || ip.is_unspecified() {
        "localhost".to_owned()
    } else {
        ip.to_string()
    }
}
