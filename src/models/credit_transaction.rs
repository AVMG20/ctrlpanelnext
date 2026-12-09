use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::billing::Credits;
use crate::models::{Server, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransactionKind {
    Deposit,
    AdminAdjustment,
    Purchase,
    SetupFee,
    ServerCharge,
    Refund,
}

/// One entry in the append-only credit ledger, which is the source of truth for every balance.
/// Write entries only through `billing::ledger`, never with `create!` directly.
#[model]
pub struct CreditTransaction {
    pub id: u64,
    pub user_id: u64,
    /// Positive for credits added, negative for credits spent.
    pub amount: Credits,
    pub balance_after: Credits,
    pub kind: TransactionKind,
    pub description: String,
    pub server_id: Option<u64>,
    pub meta: Option<serde_json::Value>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub server: BelongsTo<Option<Server>>,
}
