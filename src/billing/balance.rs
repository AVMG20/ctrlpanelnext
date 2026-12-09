//! A customer's balance: whether it pays for a purchase, how fast their servers burn it, and
//! adding credits to it.

use laravel::model::update;
use laravel::notification;
use laravel::time::Timestamp;

use crate::billing::Credits;
use crate::billing::ledger::{self, Entry};
use crate::billing::pricing::{self, Quote, SECONDS_PER_MONTH};
use crate::billing::servers::{self, BILLABLE, HOUR};
use crate::models::{CreditTransaction, Server, Setting, TransactionKind, User};
use crate::notifications::CreditsAdjusted;
use crate::settings::{Billing, Branding};

/// What a customer must hold to buy a quoted server: its setup fee, its first hour, and the
/// minimum hours of running cost the store requires on top.
pub fn required_balance(quote: &Quote, settings: &Billing) -> Credits {
    let hours = 1 + i64::from(settings.minimum_balance_hours);

    quote.setup_fee + pricing::prorated_cost(quote.monthly, hours * HOUR)
}

/// Whether the user's balance, as loaded, pays for buying the quoted server.
pub async fn can_afford(user: &User, quote: &Quote) -> laravel::Result<bool> {
    let settings = Setting::get::<Billing>().await?;

    Ok(user.balance >= required_balance(quote, &settings))
}

/// What the user's billed servers cost per month together.
pub async fn monthly_burn(user: &User) -> laravel::Result<Credits> {
    let servers = user.servers().filter(Server::status.is_in(BILLABLE)).get().await?;

    Ok(servers.iter().map(|server| server.price_per_month).sum())
}

/// How many whole seconds a balance lasts at a monthly burn, or `None` when nothing is billed.
pub fn runway_seconds(balance: Credits, monthly: Credits) -> Option<i64> {
    if monthly <= Credits::ZERO {
        return None;
    }

    let seconds = i128::from(balance.units().max(0)) * i128::from(SECONDS_PER_MONTH) / i128::from(monthly.units());

    Some(i64::try_from(seconds).unwrap_or(i64::MAX))
}

/// When a balance runs out at a monthly burn, or `None` when nothing is billed.
pub fn runs_out_at(balance: Credits, monthly: Credits) -> Option<Timestamp> {
    let seconds = runway_seconds(balance, monthly)?;

    Timestamp::from_second(servers::now().as_second().saturating_add(seconds)).ok()
}

/// Adds credits to a user's balance, then resumes the servers that were suspended for unpaid
/// credits as far as the new balance pays for them. Payment gateways credit deposits here.
pub async fn add_credits(user: &User, entry: Entry) -> laravel::Result<CreditTransaction> {
    let transaction = ledger::record(user, entry).await?;

    update!(User::query().filter(User::id.eq(user.id)) {
        low_balance_warned_at: None::<Timestamp>,
    })
    .await?;
    servers::resume_suspended(user).await?;

    Ok(transaction)
}

/// An admin's change to a user's balance, positive or negative, with the reason the user sees.
pub async fn adjust(user: &User, amount: Credits, reason: &str) -> laravel::Result<CreditTransaction> {
    let entry = Entry::new(TransactionKind::AdminAdjustment, amount, reason);
    let transaction = if amount > Credits::ZERO {
        add_credits(user, entry).await?
    } else {
        ledger::record(user, entry).await?
    };

    notification::to(user)
        .queue(CreditsAdjusted {
            store_name: Setting::get::<Branding>().await?.store_name,
            amount,
            balance: transaction.balance_after,
            reason: reason.to_owned(),
        })
        .await?;

    Ok(transaction)
}
