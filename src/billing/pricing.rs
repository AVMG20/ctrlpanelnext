use serde::{Deserialize, Serialize};

use crate::billing::Credits;
use crate::models::{AddonResource, Limits, OfferedAddon, Product, ProductOption, ProductOptionValue};

/// Prices are monthly, and a billing month is defined as 730 hours.
pub const HOURS_PER_MONTH: i64 = 730;
pub const SECONDS_PER_MONTH: i64 = HOURS_PER_MONTH * 60 * 60;

/// A customer's choice for one product option.
#[derive(Clone, Copy)]
pub struct OptionChoice<'a> {
    pub option: &'a ProductOption,
    pub value: &'a ProductOptionValue,
}

/// How many units of an addon a customer wants, on the terms the product offers it.
#[derive(Clone, Copy)]
pub struct AddonChoice<'a> {
    pub addon: &'a OfferedAddon,
    pub quantity: u32,
}

/// What a configured product costs and what it provides.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Quote {
    pub monthly: Credits,
    /// The monthly price spread over 730 hours, rounded down, for display. Charge with
    /// [`prorated_cost`] rather than multiplying this.
    pub hourly: Credits,
    pub setup_fee: Credits,
    pub limits: Limits,
    pub configuration: Configuration,
}

/// The priced choices behind a server, kept on the server as a snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuration {
    pub options: Vec<ChosenOption>,
    pub addons: Vec<ChosenAddon>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenOption {
    pub product_option_id: u64,
    pub product_option_value_id: u64,
    pub name: String,
    pub env_key: String,
    pub label: String,
    pub value: String,
    pub price_per_month: Credits,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenAddon {
    pub addon_id: u64,
    pub name: String,
    pub resource: AddonResource,
    pub amount: u32,
    pub quantity: u32,
    /// The monthly price of one unit.
    pub price_per_month: Credits,
}

impl Configuration {
    /// The template variables the chosen options set, keyed by variable name.
    pub fn environment(&self) -> std::collections::BTreeMap<String, String> {
        self.options
            .iter()
            .map(|option| (option.env_key.clone(), option.value.clone()))
            .collect()
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PricingError {
    #[error("That choice doesn't belong to this product.")]
    ForeignOption,
    #[error("That choice for {option} isn't sold with this product.")]
    NotSold { option: String },
    #[error("The {addon} addon isn't available.")]
    AddonUnavailable { addon: String },
    #[error("At most {max} of the {addon} addon may be added.")]
    TooManyAddons { addon: String, max: u32 },
}

/// Prices a product with the chosen option values and addon quantities. The caller makes sure
/// the addons are offered for the product.
pub fn quote(
    product: &Product,
    options: &[OptionChoice<'_>],
    addons: &[AddonChoice<'_>],
) -> Result<Quote, PricingError> {
    let mut monthly = product.price_per_month;
    let mut limits = product.limits;
    let mut configuration = Configuration::default();

    for choice in options {
        if choice.option.product_id != product.id || choice.value.product_option_id != choice.option.id {
            return Err(PricingError::ForeignOption);
        }

        if !choice.option.is_offered || !choice.value.is_offered {
            return Err(PricingError::NotSold {
                option: choice.option.name.clone(),
            });
        }

        monthly += choice.value.price_per_month;
        configuration.options.push(ChosenOption {
            product_option_id: choice.option.id,
            product_option_value_id: choice.value.id,
            name: choice.option.name.clone(),
            env_key: choice.option.env_key.clone(),
            label: choice.value.label.clone(),
            value: choice.value.value.clone(),
            price_per_month: choice.value.price_per_month,
        });
    }

    for choice in addons.iter().filter(|choice| choice.quantity > 0) {
        let addon = &choice.addon.model;
        let terms = &choice.addon.join;

        if !addon.is_active {
            return Err(PricingError::AddonUnavailable {
                addon: addon.name.clone(),
            });
        }

        let max = terms.max_quantity_of(addon);
        if choice.quantity > max {
            return Err(PricingError::TooManyAddons {
                addon: addon.name.clone(),
                max,
            });
        }

        let price_per_month = terms.price_of(addon);
        monthly += price_per_month * i64::from(choice.quantity);
        raise(
            &mut limits,
            addon.resource,
            addon.amount.saturating_mul(choice.quantity),
        );
        configuration.addons.push(ChosenAddon {
            addon_id: addon.id,
            name: addon.name.clone(),
            resource: addon.resource,
            amount: addon.amount,
            quantity: choice.quantity,
            price_per_month,
        });
    }

    Ok(Quote {
        monthly,
        hourly: prorated_cost(monthly, 60 * 60),
        setup_fee: product.setup_fee,
        limits,
        configuration,
    })
}

/// What running at a monthly price costs for the first `seconds` of a period, rounded down.
///
/// Settle repeatedly by charging `prorated_cost(monthly, elapsed) - already_charged` (see
/// [`amount_due`]): each charge rounds the cumulative total, so hourly settlements never drift
/// and a full 730-hour month costs exactly `monthly`.
pub fn prorated_cost(monthly: Credits, seconds: i64) -> Credits {
    let cost = i128::from(monthly.units()) * i128::from(seconds.max(0)) / i128::from(SECONDS_PER_MONTH);

    Credits::from_units(i64::try_from(cost).unwrap_or(i64::MAX))
}

/// What's left to charge for a period after `already_charged` has been taken.
pub fn amount_due(monthly: Credits, elapsed_seconds: i64, already_charged: Credits) -> Credits {
    (prorated_cost(monthly, elapsed_seconds) - already_charged).max(Credits::ZERO)
}

fn raise(limits: &mut Limits, resource: AddonResource, amount: u32) {
    let limit = match resource {
        AddonResource::Ports => &mut limits.port_limit,
        AddonResource::Backups => &mut limits.backup_limit,
    };

    *limit = limit.saturating_add(amount);
}
