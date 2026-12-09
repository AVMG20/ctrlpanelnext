//! The customer's billing page: balance, burn rate, what each server costs, and the ledger.

pub mod cancellations;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::billing::pricing::{self, HOURS_PER_MONTH};
use crate::billing::{self, BILLABLE, Credits};
use crate::models::{CreditTransaction, Server, ServerStatus, Setting, SuspensionReason, TransactionKind, User};
use crate::settings::Billing;

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let settings = Setting::get::<Billing>().await?;
    let servers = user
        .servers()
        .filter(Server::status.is_in(BILLABLE) | Server::status.eq(ServerStatus::Suspended))
        .order_by(Server::created_at.desc())
        .order_by(Server::id.desc())
        .get()
        .await?;
    let monthly: Credits = servers
        .iter()
        .filter(|server| BILLABLE.contains(&server.status))
        .map(|server| server.price_per_month)
        .sum();
    let runway = billing::runway_seconds(user.balance, monthly);
    let transactions = user
        .credit_transactions()
        .with(CreditTransaction::server)
        .order_by(CreditTransaction::created_at.desc())
        .order_by(CreditTransaction::id.desc())
        .paginate(25)
        .await?
        .map(TransactionRow::from);
    let now = laravel::now().timestamp();
    let now = Timestamp::from_second(now.as_second()).unwrap_or(now);

    Ok(inertia::render(
        "Billing/Index",
        props! {
            balance => user.balance,
            balance_formatted => user.balance.formatted(),
            burn => json!({
                "monthly": monthly,
                "monthly_formatted": monthly.formatted(),
                "hourly_formatted": pricing::prorated_cost(monthly, 60 * 60).formatted(),
                "runs_out_at": billing::runs_out_at(user.balance, monthly),
                "hours_left": runway.map(|seconds| seconds / 3600),
                "is_low": runway.is_some_and(|seconds| seconds < i64::from(settings.low_balance_warning_hours) * 3600),
            }),
            servers => servers.iter().map(|server| ServerCost::new(server, now)).collect::<Vec<_>>(),
            previewed_at => now,
            hours_per_month => HOURS_PER_MONTH,
            transactions,
        },
    ))
}

/// What one server costs and what cancelling it now would refund.
#[derive(Serialize)]
struct ServerCost {
    uuid: String,
    name: String,
    status: ServerStatus,
    suspension_reason: Option<SuspensionReason>,
    monthly_formatted: String,
    hourly_formatted: String,
    paid_until: Option<Timestamp>,
    refund_formatted: String,
}

impl ServerCost {
    fn new(server: &Server, now: Timestamp) -> Self {
        Self {
            uuid: server.uuid.to_string(),
            name: server.name.clone(),
            status: server.status,
            suspension_reason: server.suspension_reason,
            monthly_formatted: server.price_per_month.formatted(),
            hourly_formatted: pricing::prorated_cost(server.price_per_month, 60 * 60).formatted(),
            paid_until: server.billed_until,
            refund_formatted: billing::preview_cancellation(server, now).refund_formatted,
        }
    }
}

/// A ledger entry as the billing pages list it.
#[derive(Serialize)]
pub struct TransactionRow {
    id: u64,
    amount: Credits,
    amount_formatted: String,
    balance_after_formatted: String,
    kind: TransactionKind,
    description: String,
    server: Option<String>,
    created_at: Timestamp,
}

impl From<CreditTransaction> for TransactionRow {
    fn from(transaction: CreditTransaction) -> Self {
        Self {
            id: transaction.id,
            amount: transaction.amount,
            amount_formatted: transaction.amount.formatted(),
            balance_after_formatted: transaction.balance_after.formatted(),
            kind: transaction.kind,
            server: transaction.server.as_ref().map(|server| server.name.clone()),
            description: transaction.description,
            created_at: transaction.created_at,
        }
    }
}
