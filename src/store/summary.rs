use serde::Serialize;

use crate::billing::Credits;
use crate::billing::pricing::Quote;
use crate::models::{Limits, Product};

/// A quote as the storefront's order summary shows it, with every amount ready to display.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct QuoteSummary {
    pub monthly: Credits,
    pub monthly_formatted: String,
    pub hourly: Credits,
    pub hourly_formatted: String,
    pub setup_fee: Credits,
    pub setup_fee_formatted: String,
    pub limits: Limits,
    pub lines: Vec<QuoteLine>,
}

/// One priced row of the summary: the plan itself, a chosen option, or an addon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct QuoteLine {
    pub label: String,
    pub detail: Option<String>,
    pub monthly: Credits,
    pub monthly_formatted: String,
}

impl QuoteSummary {
    pub fn new(product: &Product, quote: &Quote) -> Self {
        let plan = QuoteLine::new(product.name.clone(), None, product.price_per_month);
        let options = quote
            .configuration
            .options
            .iter()
            .map(|option| QuoteLine::new(option.name.clone(), Some(option.label.clone()), option.price_per_month));
        let addons = quote.configuration.addons.iter().map(|addon| {
            QuoteLine::new(
                addon.name.clone(),
                (addon.quantity > 1).then(|| format!("× {}", addon.quantity)),
                addon.price_per_month * i64::from(addon.quantity),
            )
        });

        Self {
            monthly: quote.monthly,
            monthly_formatted: quote.monthly.formatted(),
            hourly: quote.hourly,
            hourly_formatted: quote.hourly.formatted(),
            setup_fee: quote.setup_fee,
            setup_fee_formatted: quote.setup_fee.formatted(),
            limits: quote.limits,
            lines: std::iter::once(plan).chain(options).chain(addons).collect(),
        }
    }
}

impl QuoteLine {
    fn new(label: String, detail: Option<String>, monthly: Credits) -> Self {
        Self {
            label,
            detail,
            monthly,
            monthly_formatted: monthly.formatted(),
        }
    }
}
