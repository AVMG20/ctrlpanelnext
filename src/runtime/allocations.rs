//! The host port pool. Ports are claimed with a conditional update (`... WHERE server_id IS
//! NULL`), so two servers racing for the same ports can never both get one, on SQLite or
//! PostgreSQL.

use std::net::IpAddr;

use laravel::db;
use laravel::errors::Status;
use laravel::model::{row, update};

use crate::models::{Allocation, Server};

const CLAIM_ATTEMPTS: usize = 5;

#[derive(Debug, thiserror::Error, Status)]
pub enum AllocationError {
    #[error("No free ports are left on this node. Add ports in the admin area.")]
    #[status(503)]
    Exhausted,

    #[error("Other servers kept claiming the same ports. Try again.")]
    #[status(503)]
    Contended,
}

/// Gives the server `count` free ports, preferring consecutive ones on one IP (games such as
/// Valheim also listen on the port after their primary). The lowest becomes the primary port.
/// A server that already has ports keeps them.
pub async fn assign(server: &Server, count: u32) -> laravel::Result<Vec<Allocation>> {
    let existing = of(server).await?;
    if !existing.is_empty() {
        return Ok(existing);
    }

    let count = count.max(1) as usize;

    for _ in 0..CLAIM_ATTEMPTS {
        let free = Allocation::query()
            .filter(Allocation::server_id.is_null())
            .order_by(Allocation::ip)
            .order_by(Allocation::port)
            .get()
            .await?;
        let ids = pick(&free, count).ok_or(AllocationError::Exhausted)?;

        match claim(server, &ids).await {
            Ok(()) => return of(server).await,
            Err(error) if error.is::<Contention>() => continue,
            Err(error) => return Err(error),
        }
    }

    Err(AllocationError::Contended.into())
}

/// Returns the server's ports to the pool.
pub async fn release(server: &Server) -> laravel::Result<u64> {
    let released = update!(Allocation::query().filter(Allocation::server_id.eq(server.id)) {
        server_id: None::<u64>,
        is_primary: false,
    })
    .await?;

    Ok(released)
}

/// The server's ports, primary first.
pub async fn of(server: &Server) -> laravel::Result<Vec<Allocation>> {
    Allocation::query()
        .filter(Allocation::server_id.eq(server.id))
        .order_by(Allocation::is_primary.desc())
        .order_by(Allocation::port)
        .get()
        .await
}

/// Adds every port in the range to the pool, skipping ports that already exist.
pub async fn add_range(ip: IpAddr, start: u16, end: u16) -> laravel::Result<()> {
    let rows = (start..=end).map(|port| row!(Allocation { ip, port }));

    Allocation::upsert(rows, (Allocation::ip, Allocation::port), [Allocation::ip]).await?;

    Ok(())
}

/// Removes free ports from the pool; ports a server holds are left alone.
pub async fn remove_free(ids: &[u64]) -> laravel::Result<u64> {
    Allocation::query()
        .filter(Allocation::id.is_in(ids))
        .filter(Allocation::server_id.is_null())
        .delete()
        .await
}

#[derive(Debug, thiserror::Error)]
#[error("the ports were claimed by another server")]
struct Contention;

async fn claim(server: &Server, ids: &[u64]) -> laravel::Result<()> {
    let server_id = server.id;
    let primary = ids[0];

    db::transaction(async |_| {
        let claimed = update!(Allocation::query()
            .filter(Allocation::id.is_in(ids))
            .filter(Allocation::server_id.is_null()) {
            server_id: Some(server_id),
        })
        .await?;

        if claimed as usize != ids.len() {
            return Err(Contention.into());
        }

        update!(Allocation::query().filter(Allocation::id.eq(primary)) { is_primary: true }).await?;

        Ok(())
    })
    .await
}

/// The first run of `count` consecutive ports on one IP, or else the first `count` free ports.
fn pick(free: &[Allocation], count: usize) -> Option<Vec<u64>> {
    if free.len() < count {
        return None;
    }

    let consecutive = free.windows(count).find(|window| {
        window
            .windows(2)
            .all(|pair| pair[0].ip == pair[1].ip && u32::from(pair[0].port) + 1 == u32::from(pair[1].port))
    });

    let chosen = consecutive.unwrap_or(&free[..count]);

    Some(chosen.iter().map(|allocation| allocation.id).collect())
}
