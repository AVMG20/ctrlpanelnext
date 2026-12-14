use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::http::handlers::store::{self, DraftPreview, ProductCard};
use crate::models::{Category, Product, Setting, User};
use crate::settings::StoreContent;

pub async fn show(auth: Auth<User>, category: Category) -> laravel::Result<Page> {
    laravel::abort_unless(category.is_visible || store::is_previewer(&auth).await?, 404)?;

    page(category, None).await
}

/// The category page, for customers or, with a [`DraftPreview`], for the admin editing it.
pub async fn page(category: Category, draft_preview: Option<DraftPreview>) -> laravel::Result<Page> {
    let products = category
        .products()
        .filter(Product::is_listed())
        .order_by(Product::sort_order)
        .order_by(Product::id)
        .get()
        .await?
        .iter()
        .map(|product| ProductCard::new(product, &category))
        .collect::<Vec<_>>();

    let mut meta = Head::new().title(&category.name);
    if let Some(description) = &category.description {
        meta = meta.description(description);
    }
    head::merge(meta);

    Ok(inertia::render(
        "Store/Category",
        props! {
            category => CategoryPage::new(category).await?,
            products,
            categories => store::navigation().await?,
            store_content => Setting::get::<StoreContent>().await?,
            draft_preview,
        },
    ))
}

#[derive(Serialize)]
struct CategoryPage {
    name: String,
    slug: String,
    description: Option<String>,
    icon: Option<String>,
    image_url: Option<String>,
    is_visible: bool,
    content_before: Option<String>,
    content_after: Option<String>,
}

impl CategoryPage {
    async fn new(category: Category) -> laravel::Result<Self> {
        Ok(Self {
            image_url: store::public_url(category.image_path.as_deref()).await?,
            name: category.name,
            slug: category.slug,
            description: category.description,
            icon: category.icon,
            is_visible: category.is_visible,
            content_before: category.content_before,
            content_after: category.content_after,
        })
    }
}
