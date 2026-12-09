//! The billing rules: grace period, low-balance warnings, and the minimum balance to buy.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::Setting;
use crate::settings::Billing;

#[laravel::input]
#[validate(authenticated)]
pub struct BillingSettings {
    #[validate(required, min_value(1), max_value(365))]
    pub grace_period_days: u32,
    #[validate(required, min_value(0), max_value(720))]
    pub low_balance_warning_hours: u32,
    #[validate(required, min_value(0), max_value(720))]
    pub minimum_balance_hours: u32,
}

pub async fn show() -> laravel::Result<Page> {
    let settings = Setting::get::<Billing>().await?;

    Ok(inertia::render("Admin/Settings/Billing", props! { settings }))
}

pub async fn update(Valid(input): Valid<BillingSettings>) -> laravel::Result<Redirect> {
    Setting::put(&Billing {
        grace_period_days: input.grace_period_days,
        low_balance_warning_hours: input.low_balance_warning_hours,
        minimum_balance_hours: input.minimum_balance_hours,
    })
    .await?;
    inertia::flash("success", "Billing settings saved.")?;

    Ok(Redirect::back())
}
