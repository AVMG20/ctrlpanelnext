//! What billing does to a server's lifecycle. Billing only changes the stored status and emits
//! these; the Docker runtime listens to stop, start, or remove the container.

use laravel::event::Event;

use crate::billing::Credits;
use crate::models::SuspensionReason;

/// The server must stop: its owner ran out of credits, or an admin suspended it.
#[derive(Clone, Debug, Event)]
pub struct ServerSuspended {
    pub server_id: u64,
    pub user_id: u64,
    pub reason: SuspensionReason,
}

/// The suspension was lifted and billing resumed, so the server may start again.
#[derive(Clone, Debug, Event)]
pub struct ServerUnsuspended {
    pub server_id: u64,
    pub user_id: u64,
}

/// The customer cancelled the server and was refunded its unused prepaid time.
#[derive(Clone, Debug, Event)]
pub struct ServerCancelled {
    pub server_id: u64,
    pub user_id: u64,
    pub refund: Credits,
}

/// A server suspended for unpaid credits outlasted the grace period; its container and data
/// should be removed.
#[derive(Clone, Debug, Event)]
pub struct ServerTerminated {
    pub server_id: u64,
    pub user_id: u64,
}
