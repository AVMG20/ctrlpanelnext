use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::models::Setting;
use crate::settings::{Billing, Branding, Docker, Network, StoreContent};

pub async fn index() -> laravel::Result<Page> {
    Ok(inertia::render(
        "Admin/Settings/Index",
        props! {
            settings => json!({
                "branding": Setting::get::<Branding>().await?,
                "store": Setting::get::<StoreContent>().await?,
                "billing": Setting::get::<Billing>().await?,
                "network": Setting::get::<Network>().await?,
                "docker": Setting::get::<Docker>().await?,
            }),
        },
    ))
}
