use laravel::inertia::{self, Page, props};

use crate::models::Addon;

pub async fn index() -> laravel::Result<Page> {
    let addons = Addon::query().order_by(Addon::sort_order).get().await?;

    Ok(inertia::render("Admin/Addons/Index", props! { addons }))
}
