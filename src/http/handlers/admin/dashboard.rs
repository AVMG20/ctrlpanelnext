use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::billing::Credits;
use crate::models::{CreditTransaction, Product, Server, TransactionKind, User};

pub async fn show() -> laravel::Result<Page> {
    let revenue: Option<i64> = CreditTransaction::query()
        .filter(CreditTransaction::kind.is_in([
            TransactionKind::Purchase,
            TransactionKind::SetupFee,
            TransactionKind::ServerCharge,
        ]))
        .sum(CreditTransaction::amount)
        .await?;

    Ok(inertia::render(
        "Admin/Overview",
        props! {
            stats => json!({
                "users": User::query().count().await?,
                "servers": Server::query().count().await?,
                "products": Product::query().count().await?,
                "revenue_formatted": (-Credits::from_units(revenue.unwrap_or(0))).formatted(),
            }),
        },
    ))
}
