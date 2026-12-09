//! Notifications sent to customers by email and on their dashboard. Add each notification here
//! (or in a domain file next to this one) as a `#[notification]` impl with a `mail` method and a
//! `#[via(Database)] fn database(&self, user: &User) -> DatabaseMessage` method.

mod database;

pub use database::{Database, DatabaseMessage};
