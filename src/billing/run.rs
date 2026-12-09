//! The billing run the scheduler starts every minute: settle due servers, resume servers whose
//! owners can pay again, terminate suspensions past their grace period, and warn customers.

use laravel::db::{self, col};
use laravel::model::update;
use laravel::notification;
use laravel::stream::TryStreamExt;
use laravel::time::Timestamp;

use crate::billing::Credits;
use crate::billing::balance;
use crate::billing::servers::{self, BILLABLE, HOUR};
use crate::models::{Server, ServerStatus, Setting, SuspensionReason, User};
use crate::notifications::{LowBalanceWarning, TerminationWarning};
use crate::settings::{Billing, Branding};

/// Warn about a termination this long before it happens...
const TERMINATION_WARNING_HOURS: i64 = 24;

/// What one billing run did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub hours_charged: u32,
    pub suspended: u32,
    pub resumed: u32,
    pub terminated: u32,
    pub termination_warnings: u32,
    pub low_balance_warnings: u32,
}

/// Runs every billing step once. Each step is idempotent, so overlapping runs never charge,
/// suspend, or warn twice.
pub async fn run() -> laravel::Result<Summary> {
    let settings = Setting::get::<Billing>().await?;
    let mut summary = Summary::default();

    settle_due(&mut summary).await?;
    summary.resumed = resume_payable().await?;
    terminate_expired(&settings, &mut summary).await?;
    warn_low_balances(&settings, &mut summary).await?;

    Ok(summary)
}

async fn settle_due(summary: &mut Summary) -> laravel::Result<()> {
    let mut due = Server::query()
        .filter(Server::status.is_in(BILLABLE) & Server::billed_until.le(servers::now()))
        .chunk_by_id(100);

    while let Some(page) = due.try_next().await? {
        for mut server in page {
            let settled = servers::settle(&mut server).await?;

            summary.hours_charged += settled.hours;
            summary.suspended += u32::from(settled.suspended);
        }
    }

    Ok(())
}

/// Credits normally resume servers the moment they're added; this catches balances raised any
/// other way...
async fn resume_payable() -> laravel::Result<u32> {
    let owners = Server::query()
        .filter(
            Server::status.eq(ServerStatus::Suspended)
                & Server::suspension_reason.eq(SuspensionReason::InsufficientCredits),
        )
        .select_column(Server::user_id);
    let users = User::query()
        .filter(User::id.is_in(owners) & User::balance.gt(Credits::ZERO))
        .get()
        .await?;
    let mut resumed = 0;

    for user in &users {
        resumed += servers::resume_suspended(user).await?;
    }

    Ok(resumed)
}

async fn terminate_expired(settings: &Billing, summary: &mut Summary) -> laravel::Result<()> {
    let now = servers::now();
    let suspended = Server::query()
        .filter(
            Server::status.eq(ServerStatus::Suspended)
                & Server::suspension_reason.eq(SuspensionReason::InsufficientCredits),
        )
        .get()
        .await?;
    let store_name = Setting::get::<Branding>().await?.store_name;

    for mut server in suspended {
        let Some(suspended_at) = server.suspended_at else {
            continue;
        };
        let terminates_at = servers::termination_due(suspended_at, settings);

        if terminates_at <= now {
            summary.terminated += u32::from(servers::terminate(&mut server).await?);
        } else if server.termination_warned_at.is_none()
            && terminates_at.as_second() - now.as_second() <= TERMINATION_WARNING_HOURS * HOUR
            && warn_termination(&server, terminates_at, &store_name).await?
        {
            summary.termination_warnings += 1;
        }
    }

    Ok(())
}

/// Claims the server's termination warning before sending it, so overlapping runs warn once.
async fn warn_termination(server: &Server, terminates_at: Timestamp, store_name: &str) -> laravel::Result<bool> {
    let claimed = update!(Server::query().filter(
        Server::id.eq(server.id) & Server::termination_warned_at.is_null()
    ) {
        termination_warned_at: servers::now(),
    })
    .await?;

    if claimed == 0 {
        return Ok(false);
    }

    notification::to(&User::find_or_fail(server.user_id).await?)
        .queue(TerminationWarning {
            store_name: store_name.to_owned(),
            server_name: server.name.clone(),
            terminates_at,
        })
        .await?;

    Ok(true)
}

#[derive(db::FromRow)]
struct Burn {
    user_id: u64,
    monthly: i64,
}

/// Warns each customer whose billed servers burn through their balance within the warning
/// window, at most once per window.
async fn warn_low_balances(settings: &Billing, summary: &mut Summary) -> laravel::Result<()> {
    let window = i64::from(settings.low_balance_warning_hours) * HOUR;

    if window == 0 {
        return Ok(());
    }

    let burns: Vec<Burn> = db::table("servers")
        .select((
            "user_id",
            db::raw!("CAST(SUM(price_per_month) AS BIGINT)").alias("monthly"),
        ))
        .filter(col("status").is_in(BILLABLE))
        .group_by(["user_id"])
        .get()
        .await?;
    let now = servers::now();
    let warn_again_after = Timestamp::from_second(now.as_second() - window).unwrap_or(now);
    let store_name = Setting::get::<Branding>().await?.store_name;
    let users = User::find_many(burns.iter().map(|burn| burn.user_id)).await?;

    for user in users {
        let monthly = burns
            .iter()
            .find(|burn| burn.user_id == user.id)
            .map_or(Credits::ZERO, |burn| Credits::from_units(burn.monthly));
        let Some(runway) = balance::runway_seconds(user.balance, monthly) else {
            continue;
        };
        let recently_warned = user.low_balance_warned_at.is_some_and(|at| at > warn_again_after);

        if runway >= window || recently_warned {
            continue;
        }

        let unchanged = match user.low_balance_warned_at {
            Some(at) => User::low_balance_warned_at.eq(at),
            None => User::low_balance_warned_at.is_null(),
        };
        let claimed = update!(User::query().filter(User::id.eq(user.id) & unchanged) {
            low_balance_warned_at: now,
        })
        .await?;

        if claimed == 0 {
            continue;
        }

        notification::to(&user)
            .queue(LowBalanceWarning {
                store_name: store_name.clone(),
                balance: user.balance,
                hours_left: runway / HOUR,
            })
            .await?;
        summary.low_balance_warnings += 1;
    }

    Ok(())
}
