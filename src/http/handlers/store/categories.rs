use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::http::handlers::store::{self, ProductCard};
use crate::models::{Category, Product};

pub async fn show(category: Category) -> laravel::Result<Page> {
    laravel::abort_unless(category.is_visible, 404)?;

    let products = category
        .products()
        .filter(Product::is_listed())
        .order_by(Product::sort_order)
        .order_by(Product::id)
        .get()
        .await?
        .iter()
        .map(|product| ProductCard::new(product, &category.slug))
        .collect::<Vec<_>>();

    let mut meta = Head::new().title(&category.name);
    if let Some(description) = &category.description {
        meta = meta.description(description);
    }
    head::merge(meta);

    Ok(inertia::render(
        "Store/Category",
        props! {
            category,
            products,
            categories => store::navigation().await?,
        },
    ))
}
