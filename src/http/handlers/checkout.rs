use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::http::handlers::store::ProductCard;
use crate::models::{Category, Product};

pub async fn show(product: Product) -> laravel::Result<Page> {
    laravel::abort_unless(product.is_visible, 404)?;

    let category = Category::find_or_fail(product.category_id).await?;

    head::merge(Head::new().title("Checkout"));

    Ok(inertia::render(
        "Checkout/Show",
        props! {
            product => ProductCard::new(&product, &category.slug),
        },
    ))
}
