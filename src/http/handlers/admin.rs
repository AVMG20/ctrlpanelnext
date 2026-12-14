//! The admin area. Every route here runs behind `Authenticate` and `ensure_admin`.

pub mod addons;
pub mod allocations;
pub mod billing_settings;
pub mod branding;
pub mod categories;
pub mod category_drafts;
pub mod category_order;
pub mod credit_adjustments;
pub mod dashboard;
pub mod game_template_exports;
pub mod game_template_imports;
pub mod game_template_previews;
pub mod game_templates;
pub mod product_copies;
pub mod product_drafts;
pub mod products;
pub mod servers;
pub mod settings;
pub mod store_content;
pub mod users;

use laravel::time::Timestamp;
use serde::Serialize;

/// The answer to an autosaved draft, for the edit form's status line.
#[derive(Serialize)]
pub struct DraftSaved {
    pub saved_at: Option<Timestamp>,
}
