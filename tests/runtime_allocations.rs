use std::net::{IpAddr, Ipv4Addr};

use app::models::{Allocation, Server, User};
use app::runtime::allocations::{self, AllocationError};
use laravel::model::create;
use laravel::testing::prelude::*;

const IP: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

async fn pool(ports: &[u16]) -> laravel::Result<()> {
    for port in ports {
        create!(Allocation { ip: IP, port: *port }).await?;
    }

    Ok(())
}

#[laravel::test]
async fn servers_get_consecutive_ports_with_the_lowest_as_primary(_app: Application) -> laravel::Result<()> {
    pool(&[27_000, 27_002, 27_003, 27_004]).await?;
    let server = Server::factory().create().await?;

    let assigned = allocations::assign(&server, 2).await?;

    let ports: Vec<u16> = assigned.iter().map(|allocation| allocation.port).collect();
    assert_eq!(ports, [27_002, 27_003]);
    assert!(assigned[0].is_primary);
    assert!(!assigned[1].is_primary);
    assert!(
        assigned
            .iter()
            .all(|allocation| allocation.server_id == Some(server.id))
    );

    Ok(())
}

#[laravel::test]
async fn scattered_ports_are_used_when_no_run_is_free(_app: Application) -> laravel::Result<()> {
    pool(&[27_100, 27_102]).await?;
    let server = Server::factory().create().await?;

    let assigned = allocations::assign(&server, 2).await?;

    assert_eq!(assigned.len(), 2);

    Ok(())
}

#[laravel::test]
async fn assigning_again_keeps_the_servers_ports(_app: Application) -> laravel::Result<()> {
    pool(&[27_200, 27_201, 27_202]).await?;
    let server = Server::factory().create().await?;

    let first = allocations::assign(&server, 1).await?;
    let second = allocations::assign(&server, 1).await?;

    assert_eq!(first[0].id, second[0].id);
    app_assert_free(2).await
}

#[laravel::test]
async fn an_exhausted_pool_is_an_error(_app: Application) -> laravel::Result<()> {
    pool(&[27_300]).await?;
    let server = Server::factory().create().await?;

    let error = allocations::assign(&server, 2)
        .await
        .expect_err("there aren't two free ports");

    assert!(error.is::<AllocationError>());
    assert_eq!(error.status(), StatusCode::SERVICE_UNAVAILABLE);
    app_assert_free(1).await
}

#[laravel::test]
async fn racing_servers_never_share_a_port(_app: Application) -> laravel::Result<()> {
    pool(&[27_400, 27_401, 27_402]).await?;
    let user = User::factory().create().await?;
    let first = create!(Server::factory() { user: &user }).await?;
    let second = create!(Server::factory() { user: &user }).await?;

    let (a, b) = tokio::join!(allocations::assign(&first, 2), allocations::assign(&second, 2));

    let granted: Vec<_> = [a, b].into_iter().filter_map(Result::ok).collect();
    assert_eq!(granted.len(), 1, "only one server can get two of three ports");

    let claimed = Allocation::query()
        .filter(Allocation::server_id.is_not_null())
        .count()
        .await?;
    assert_eq!(claimed, 2);

    Ok(())
}

#[laravel::test]
async fn released_ports_return_to_the_pool(_app: Application) -> laravel::Result<()> {
    pool(&[27_500, 27_501]).await?;
    let server = Server::factory().create().await?;
    allocations::assign(&server, 2).await?;

    let released = allocations::release(&server).await?;

    assert_eq!(released, 2);
    assert!(allocations::of(&server).await?.is_empty());
    let primaries = Allocation::query()
        .filter(Allocation::is_primary.eq(true))
        .count()
        .await?;
    assert_eq!(primaries, 0);
    app_assert_free(2).await
}

async fn app_assert_free(expected: u64) -> laravel::Result<()> {
    let free = Allocation::query()
        .filter(Allocation::server_id.is_null())
        .count()
        .await?;
    assert_eq!(free, expected);

    Ok(())
}
