//! The storefront's domain: what a customer configures on a product page ([`Selection`]), how it
//! is checked against what the product offers ([`Offer::resolve`]), and the admin-authored rich
//! text shown around the catalog ([`html`]).

pub mod html;
pub mod images;
pub mod order;
mod selection;
mod summary;

use laravel::numeric::Decimal;

use crate::billing::Credits;

pub use selection::{ConfiguredProduct, Offer, Selection, SelectionError};
pub use summary::{QuoteLine, QuoteSummary};

/// Converts a credit amount typed into an admin form, such as `12.345`, into exact units. Validate
/// the field with `decimal(0, 3)` and a `max_value` first, so no fraction of a unit is lost.
pub fn credits(amount: &Decimal) -> Credits {
    let units = amount.clone() * Decimal::from(Credits::UNITS_PER_CREDIT);

    Credits::from_units(units.round(0).to_i64().unwrap_or(i64::MAX))
}
