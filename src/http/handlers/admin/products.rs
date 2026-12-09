use laravel::inertia::{self, Page, props};

use crate::models::Product;

pub async fn index() -> laravel::Result<Page> {
    let products = Product::query().order_by(Product::sort_order).get().await?;

    Ok(inertia::render("Admin/Products/Index", props! { products }))
}
