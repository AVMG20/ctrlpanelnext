use std::net::{IpAddr, Ipv4Addr};

use app::models::{Allocation, Server, Setting, User};
use app::settings::Network;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn server_with_ports() -> laravel::Result<(Server, User)> {
    let owner = User::factory().create().await?;
    let server = create!(Server::factory().active() { user: &owner }).await?;
    let any = IpAddr::V4(Ipv4Addr::UNSPECIFIED);

    create!(Allocation {
        ip: any,
        port: 25566_u16,
        server_id: Some(server.id)
    })
    .await?;
    create!(Allocation {
        ip: any,
        port: 25565_u16,
        server_id: Some(server.id),
        is_primary: true
    })
    .await?;
    create!(Allocation {
        ip: any,
        port: 25567_u16
    })
    .await?;

    Ok((server, owner))
}

fn url(server: &Server) -> String {
    format!("/servers/{}/network", server.uuid)
}

#[laravel::test]
async fn owners_see_their_ports_primary_first(app: Application) -> laravel::Result<()> {
    let (server, owner) = server_with_ports().await?;

    app.get(url(&server))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Server/Network")
        .equals("port_limit", 1)
        .has_count("allocations", 2)
        .equals(
            "allocations.0",
            json!({
                "address": "localhost:25565",
                "ip": "0.0.0.0",
                "port": 25565,
                "is_primary": true,
                "protocol": "tcp",
            }),
        )
        .equals("allocations.1.address", "localhost:25566")
        .equals("allocations.1.protocol", "tcp_udp");

    Ok(())
}

#[laravel::test]
async fn addresses_use_the_public_host(app: Application) -> laravel::Result<()> {
    let (server, owner) = server_with_ports().await?;
    Setting::put(&Network {
        public_host: "play.example.com".into(),
        ..Network::default()
    })
    .await?;

    app.get(url(&server))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("allocations.0.address", "play.example.com:25565");

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_see_the_ports(app: Application) -> laravel::Result<()> {
    let (server, _) = server_with_ports().await?;
    let stranger = User::factory().create().await?;

    app.get(url(&server)).acting_as(&stranger).await.assert_not_found();

    Ok(())
}
