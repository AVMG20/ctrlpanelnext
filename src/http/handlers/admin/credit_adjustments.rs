//! An admin adding credits to, or taking them from, a user's balance.

use laravel::inertia;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::billing::{self, Credits};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct NewAdjustment {
    /// In credits, such as `12.5` or `-3`.
    #[validate(required, decimal(0, 3))]
    pub amount: Decimal,
    #[validate(required, max_length(255))]
    pub reason: String,
}

pub async fn store(user: User, Valid(input): Valid<NewAdjustment>) -> laravel::Result<Redirect> {
    let units = (input.amount * Decimal::from(Credits::UNITS_PER_CREDIT)).to_i64();
    let Some(amount) = units.filter(|units| *units != 0).map(Credits::from_units) else {
        invalid!(amount => "Enter an amount other than zero.");
    };

    let transaction = billing::adjust(&user, amount, input.reason.trim()).await?;
    inertia::flash(
        "success",
        format!("{}'s balance is now {} credits.", user.name, transaction.balance_after),
    )?;

    Ok(Redirect::back())
}
