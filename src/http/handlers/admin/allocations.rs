use laravel::inertia::{self, Page, props};

use crate::models::Allocation;

pub async fn index() -> laravel::Result<Page> {
    let allocations = Allocation::query().order_by(Allocation::port).get().await?;

    Ok(inertia::render("Admin/Allocations/Index", props! { allocations }))
}
