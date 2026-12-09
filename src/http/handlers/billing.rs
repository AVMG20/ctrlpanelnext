use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::billing::Credits;
use crate::models::{CreditTransaction, TransactionKind, User};

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let transactions = user
        .credit_transactions()
        .order_by(CreditTransaction::created_at.desc())
        .order_by(CreditTransaction::id.desc())
        .paginate(25)
        .await?
        .map(TransactionRow::from);

    Ok(inertia::render(
        "Billing/Index",
        props! {
            balance => user.balance,
            balance_formatted => user.balance.formatted(),
            transactions,
        },
    ))
}

#[derive(Serialize)]
struct TransactionRow {
    id: u64,
    amount: Credits,
    amount_formatted: String,
    balance_after_formatted: String,
    kind: TransactionKind,
    description: String,
    created_at: String,
}

impl From<CreditTransaction> for TransactionRow {
    fn from(transaction: CreditTransaction) -> Self {
        Self {
            id: transaction.id,
            amount: transaction.amount,
            amount_formatted: transaction.amount.formatted(),
            balance_after_formatted: transaction.balance_after.formatted(),
            kind: transaction.kind,
            description: transaction.description,
            created_at: transaction.created_at.to_string(),
        }
    }
}
