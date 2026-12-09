//! Prepaid hourly billing for a server. `billed_until` is how far the server is paid; settling
//! charges the hour that starts there whenever it is not in the future, so a server is never paid
//! more than an hour ahead. Every amount is the cumulative cost since `billing_started_at` minus
//! the cumulative cost already charged, which keeps charges and refunds free of rounding drift.

use laravel::db;
use laravel::model::update;
use laravel::notification;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::billing::ledger::{self, Entry, InsufficientCredits};
use crate::billing::{Credits, pricing};
use crate::events::{ServerCancelled, ServerSuspended, ServerTerminated, ServerUnsuspended};
use crate::models::{Server, ServerStatus, Setting, SuspensionReason, TransactionKind, User};
use crate::notifications::{ServerSuspendedNotice, ServerTerminatedNotice};
use crate::settings::{Billing, Branding};

pub(crate) const HOUR: i64 = 60 * 60;

/// The statuses billed every hour. A server holds its resources while it installs, so that time
/// is billed too.
pub const BILLABLE: [ServerStatus; 3] = [
    ServerStatus::Installing,
    ServerStatus::InstallFailed,
    ServerStatus::Active,
];

/// What settling a server did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    pub hours: u32,
    pub suspended: bool,
}

/// What cancelling a server at a given moment refunds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CancellationPreview {
    pub refund: Credits,
    pub refund_formatted: String,
    pub paid_until: Option<Timestamp>,
}

/// Starts billing a newly bought server and charges its first hour in advance. Fails with
/// [`InsufficientCredits`] when the balance can't cover that hour, so call it inside the
/// checkout's transaction to roll the purchase back with it.
pub async fn start(server: &mut Server) -> laravel::Result<()> {
    let user = User::find_or_fail(server.user_id).await?;
    let now = now();
    let mut started = server.clone();
    started.billing_started_at = Some(now);

    db::transaction(async |_| {
        update!(Server::query().filter(Server::id.eq(started.id)) {
            billing_started_at: now,
            billed_until: now,
        })
        .await?;

        charge(&started, &user, now).await
    })
    .await?;

    server.refresh().await
}

/// Charges every hour the server has started but not yet paid, catching up after the scheduler
/// was down, and suspends the server once the balance can't pay an hour. Safe to run
/// concurrently: each hour is claimed with a conditional update before it is charged.
pub async fn settle(server: &mut Server) -> laravel::Result<Settled> {
    let user = User::find_or_fail(server.user_id).await?;
    let now = now();
    let mut settled = Settled::default();

    while let Some(from) = server.billed_until.filter(|from| *from <= now) {
        if !BILLABLE.contains(&server.status) {
            break;
        }

        match charge(server, &user, from).await {
            Ok(Some(to)) => {
                server.billed_until = Some(to);
                settled.hours += 1;
            }
            Ok(None) => break,
            Err(error) if error.is::<InsufficientCredits>() => {
                settled.suspended = suspend(server, SuspensionReason::InsufficientCredits).await?;
                break;
            }
            Err(error) => return Err(error),
        }
    }

    Ok(settled)
}

/// What [`cancel`] would refund at `at`: the prepaid time after `at` that the server won't use.
pub fn preview_cancellation(server: &Server, at: Timestamp) -> CancellationPreview {
    let refund = unused_prepaid(server, whole_second(at));

    CancellationPreview {
        refund,
        refund_formatted: refund.formatted(),
        paid_until: server.billed_until,
    }
}

/// Cancels a server, refunding its unused prepaid time as a `refund` ledger entry, and stops
/// billing it. Returns the refund, or `None` when the server had already ended.
pub async fn cancel(server: &mut Server, at: Timestamp) -> laravel::Result<Option<Credits>> {
    let user = User::find_or_fail(server.user_id).await?;
    let at = whole_second(at);
    let refund = unused_prepaid(server, at);
    let paid_until = server.billed_until.map(|paid| paid.min(at));
    let ended = [
        ServerStatus::Cancelled,
        ServerStatus::Terminated,
        ServerStatus::Deleting,
    ];

    let cancelled = db::transaction(async |_| {
        let cancelled = update!(Server::query().filter(Server::id.eq(server.id) & Server::status.is_not_in(ended)) {
            status: ServerStatus::Cancelled,
            cancelled_at: at,
            billed_until: paid_until,
        })
        .await?;

        if cancelled == 0 {
            return Ok(false);
        }

        refund_unused(server, &user, refund, "Refund for cancelling").await?;

        ServerCancelled {
            server_id: server.id,
            user_id: server.user_id,
            refund,
        }
        .dispatch()
        .await?;

        Ok(true)
    })
    .await?;

    server.refresh().await?;

    Ok(cancelled.then_some(refund))
}

/// Suspends a billed server and stops billing it. Prepaid time it won't use is refunded, so the
/// suspended time is never charged. An admin may also take over a suspension for unpaid credits,
/// which keeps the server from resuming on its own. Returns whether the server was suspended.
pub async fn suspend(server: &mut Server, reason: SuspensionReason) -> laravel::Result<bool> {
    if server.status == ServerStatus::Suspended {
        if reason == SuspensionReason::Admin && server.suspension_reason != Some(reason) {
            update!(server {
                suspension_reason: reason
            })
            .await?;
        }

        return Ok(false);
    }

    let user = User::find_or_fail(server.user_id).await?;
    let now = now();
    let refund = unused_prepaid(server, now);
    let paid_until = server.billed_until.map(|paid| paid.min(now));

    let suspended = db::transaction(async |_| {
        let suspended = update!(Server::query().filter(Server::id.eq(server.id) & Server::status.is_in(BILLABLE)) {
            status: ServerStatus::Suspended,
            suspended_at: now,
            suspension_reason: reason,
            termination_warned_at: None::<Timestamp>,
            billed_until: paid_until,
        })
        .await?;

        if suspended == 0 {
            return Ok(false);
        }

        refund_unused(server, &user, refund, "Refund for suspending").await?;

        ServerSuspended {
            server_id: server.id,
            user_id: server.user_id,
            reason,
        }
        .dispatch()
        .await?;

        Ok(true)
    })
    .await?;

    server.refresh().await?;

    if suspended && reason == SuspensionReason::InsufficientCredits {
        let settings = Setting::get::<Billing>().await?;

        notification::to(&user)
            .queue(ServerSuspendedNotice {
                store_name: Setting::get::<Branding>().await?.store_name,
                server_name: server.name.clone(),
                terminates_at: termination_due(now, &settings),
            })
            .await?;
    }

    Ok(suspended)
}

/// Lifts a suspension and starts a new billing run from now, charging its first hour. Fails with
/// [`InsufficientCredits`] when the balance can't cover that hour. Returns whether the server
/// was suspended.
pub async fn unsuspend(server: &mut Server) -> laravel::Result<bool> {
    let user = User::find_or_fail(server.user_id).await?;
    let now = now();
    let mut resumed = server.clone();
    resumed.status = ServerStatus::Active;
    resumed.billing_started_at = Some(now);

    let unsuspended = db::transaction(async |_| {
        let unsuspended = update!(Server::query().filter(
            Server::id.eq(resumed.id) & Server::status.eq(ServerStatus::Suspended)
        ) {
            status: ServerStatus::Active,
            billing_started_at: now,
            billed_until: now,
            suspended_at: None::<Timestamp>,
            suspension_reason: None::<SuspensionReason>,
            termination_warned_at: None::<Timestamp>,
        })
        .await?;

        if unsuspended == 0 {
            return Ok(false);
        }

        charge(&resumed, &user, now).await?;

        ServerUnsuspended {
            server_id: resumed.id,
            user_id: resumed.user_id,
        }
        .dispatch()
        .await?;

        Ok(true)
    })
    .await?;

    server.refresh().await?;

    Ok(unsuspended)
}

/// Resumes the user's servers that were suspended for unpaid credits, oldest suspension first,
/// for as long as the balance pays each one's first hour. Admin suspensions stay in place.
pub async fn resume_suspended(user: &User) -> laravel::Result<u32> {
    let servers = user
        .servers()
        .filter(
            Server::status.eq(ServerStatus::Suspended)
                & Server::suspension_reason.eq(SuspensionReason::InsufficientCredits),
        )
        .order_by(Server::suspended_at)
        .order_by(Server::id)
        .get()
        .await?;
    let mut balance = User::find_or_fail(user.id).await?.balance;
    let mut resumed = 0;

    for mut server in servers {
        let first_hour = pricing::prorated_cost(server.price_per_month, HOUR);

        if balance < first_hour {
            break;
        }

        match unsuspend(&mut server).await {
            Ok(true) => {
                balance -= first_hour;
                resumed += 1;
            }
            Ok(false) => {}
            Err(error) if error.is::<InsufficientCredits>() => break,
            Err(error) => return Err(error),
        }
    }

    Ok(resumed)
}

/// Ends a server whose suspension for unpaid credits outlasted the grace period. Returns whether
/// the server was terminated.
pub async fn terminate(server: &mut Server) -> laravel::Result<bool> {
    let terminated = db::transaction(async |_| {
        let terminated = update!(Server::query().filter(
            Server::id.eq(server.id)
                & Server::status.eq(ServerStatus::Suspended)
                & Server::suspension_reason.eq(SuspensionReason::InsufficientCredits)
        ) {
            status: ServerStatus::Terminated,
        })
        .await?;

        if terminated == 0 {
            return Ok(false);
        }

        ServerTerminated {
            server_id: server.id,
            user_id: server.user_id,
        }
        .dispatch()
        .await?;

        Ok(true)
    })
    .await?;

    server.refresh().await?;

    if terminated {
        let user = User::find_or_fail(server.user_id).await?;

        notification::to(&user)
            .queue(ServerTerminatedNotice {
                store_name: Setting::get::<Branding>().await?.store_name,
                server_name: server.name.clone(),
            })
            .await?;
    }

    Ok(terminated)
}

/// When a server suspended for unpaid credits at `suspended_at` is terminated.
pub fn termination_due(suspended_at: Timestamp, settings: &Billing) -> Timestamp {
    suspended_at.plus(i64::from(settings.grace_period_days).saturating_mul(24).hours())
}

/// The current time to the second, so stored billing times compare exactly on every database.
pub(crate) fn now() -> Timestamp {
    whole_second(laravel::now().timestamp())
}

/// Claims the hour starting at `from` and charges it, returning where the server is now paid
/// until, or `None` when another settlement already claimed that hour.
async fn charge(server: &Server, user: &User, from: Timestamp) -> laravel::Result<Option<Timestamp>> {
    let to = from.plus(1.hour());
    let amount = cost_until(server, to) - cost_until(server, from);

    db::transaction(async |_| {
        let claimed = update!(Server::query().filter(
            Server::id.eq(server.id) & Server::billed_until.eq(from) & Server::status.is_in(BILLABLE)
        ) {
            billed_until: to,
        })
        .await?;

        if claimed == 0 {
            return Ok(None);
        }

        if amount > Credits::ZERO {
            let entry = Entry::new(
                TransactionKind::ServerCharge,
                -amount,
                format!("{} · 1 hour", server.name),
            )
            .server(server.id)
            .meta(json!({ "from": from, "to": to }));

            ledger::spend(user, entry).await?;
        }

        Ok(Some(to))
    })
    .await
}

async fn refund_unused(server: &Server, user: &User, refund: Credits, description: &str) -> laravel::Result<()> {
    if refund > Credits::ZERO {
        let entry = Entry::new(
            TransactionKind::Refund,
            refund,
            format!("{description} {}", server.name),
        )
        .server(server.id);

        ledger::record(user, entry).await?;
    }

    Ok(())
}

fn unused_prepaid(server: &Server, at: Timestamp) -> Credits {
    match server.billed_until {
        Some(paid_until) if BILLABLE.contains(&server.status) && at < paid_until => {
            cost_until(server, paid_until) - cost_until(server, at)
        }
        _ => Credits::ZERO,
    }
}

/// What the current billing run has cost by `until`, which is exactly what it has charged when
/// `until` is `billed_until`.
fn cost_until(server: &Server, until: Timestamp) -> Credits {
    match server.billing_started_at {
        Some(started) => pricing::prorated_cost(server.price_per_month, until.as_second() - started.as_second()),
        None => Credits::ZERO,
    }
}

fn whole_second(at: Timestamp) -> Timestamp {
    Timestamp::from_second(at.as_second()).unwrap_or(at)
}
