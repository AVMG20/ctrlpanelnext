//! Money and billing: the `Credits` type, product pricing, and the credit ledger. The hourly
//! billing engine belongs here as well.
//!
//! Credits are integer thousandths of a credit everywhere (balances, prices, and the ledger), and
//! a billing month is 730 hours.

mod credits;
pub mod ledger;
pub mod pricing;

pub use credits::Credits;
