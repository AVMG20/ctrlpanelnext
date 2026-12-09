use laravel::inertia::{self, Page, props};

use crate::models::Category;

pub async fn index() -> laravel::Result<Page> {
    let categories = Category::query().order_by(Category::sort_order).get().await?;

    Ok(inertia::render("Admin/Categories/Index", props! { categories }))
}
