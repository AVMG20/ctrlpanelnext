//! The append-only credit ledger. Every change to a balance is a `CreditTransaction`, written in
//! the same database transaction that updates the cached `users.balance`.

use laravel::db;
use laravel::model::create;

use crate::billing::Credits;
use crate::models::{CreditTransaction, TransactionKind, User};

/// A ledger entry about to be written.
#[derive(Clone, Debug)]
pub struct Entry {
    pub kind: TransactionKind,
    /// Positive to add credits, negative to take them.
    pub amount: Credits,
    pub description: String,
    pub server_id: Option<u64>,
    pub meta: Option<serde_json::Value>,
}

impl Entry {
    pub fn new(kind: TransactionKind, amount: Credits, description: impl Into<String>) -> Self {
        Self {
            kind,
            amount,
            description: description.into(),
            server_id: None,
            meta: None,
        }
    }

    pub fn server(mut self, server_id: u64) -> Self {
        self.server_id = Some(server_id);
        self
    }

    pub fn meta(mut self, meta: serde_json::Value) -> Self {
        self.meta = Some(meta);
        self
    }
}

#[derive(Debug, thiserror::Error)]
#[error("You don't have enough credits for this.")]
pub struct InsufficientCredits;

/// Writes an entry even when it takes the balance below zero, as metered server charges may.
pub async fn record(user: &User, entry: Entry) -> laravel::Result<CreditTransaction> {
    write(user.id, entry, true).await
}

/// Writes an entry only if the balance stays at or above zero, failing with
/// [`InsufficientCredits`] otherwise.
pub async fn spend(user: &User, entry: Entry) -> laravel::Result<CreditTransaction> {
    write(user.id, entry, false).await
}

/// Whether the user's cached balance matches the sum of their ledger.
pub async fn is_balanced(user: &User) -> laravel::Result<bool> {
    let user_id = user.id;
    let row = db::query!(
        "SELECT u.balance AS balance, COALESCE(SUM(t.amount), 0) AS total
         FROM users u LEFT JOIN credit_transactions t ON t.user_id = u.id
         WHERE u.id = {user_id} GROUP BY u.balance"
    )
    .select_one()
    .await?
    .ok_or_else(|| laravel::abort_with(404, "user not found"))?;

    let balance: i64 = row.try_get("balance")?;
    let total: i64 = row.try_get("total")?;

    Ok(balance == total)
}

async fn write(user_id: u64, entry: Entry, allow_negative: bool) -> laravel::Result<CreditTransaction> {
    db::transaction(async |tx| {
        let amount = entry.amount;

        // One atomic UPDATE keeps concurrent writers from reading a stale balance...
        let row = if allow_negative {
            db::query!(
                tx,
                "UPDATE users SET balance = balance + {amount} WHERE id = {user_id} RETURNING balance"
            )
            .update_returning()
            .await?
        } else {
            db::query!(
                tx,
                "UPDATE users SET balance = balance + {amount}
                 WHERE id = {user_id} AND balance + {amount} >= 0 RETURNING balance"
            )
            .update_returning()
            .await?
        };

        let Some(row) = row else {
            return Err(InsufficientCredits.into());
        };
        let balance_after = Credits::from_units(row.try_get("balance")?);

        create!(CreditTransaction {
            user_id,
            amount,
            balance_after,
            kind: entry.kind,
            description: &entry.description,
            server_id: entry.server_id,
            meta: entry.meta.clone(),
            created_at: laravel::now(),
        })
        .await
    })
    .await
}
