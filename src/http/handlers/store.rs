pub mod categories;
pub mod products;

use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::storage;
use serde::Serialize;

use crate::billing::Credits;
use crate::billing::pricing::prorated_cost;
use crate::models::{AdminPolicy, Category, Product, Setting, User};
use crate::settings::{Branding, StoreContent};
use crate::store::images;

pub async fn index() -> laravel::Result<Page> {
    let categories = Category::query()
        .filter(Category::is_visible.eq(true))
        .with_count(Category::products.query(|products| products.filter(Product::is_listed())))
        .with_min(
            Category::products.query(|products| products.filter(Product::is_listed())),
            Product::price_per_month,
        )
        .order_by(Category::sort_order)
        .order_by(Category::id)
        .get()
        .await?;

    let mut summaries = Vec::with_capacity(categories.len());
    for category in &categories {
        summaries.push(CategorySummary::new(category).await?);
    }

    let featured = Product::query()
        .filter(Product::is_listed() & Product::is_featured.eq(true))
        .has_where(Product::category, Category::is_visible.eq(true))
        .with(Product::category)
        .order_by(Product::sort_order)
        .order_by(Product::id)
        .limit(6)
        .get()
        .await?
        .iter()
        .map(|product| ProductCard::new(product, &product.category))
        .collect::<Vec<_>>();

    head::merge(Head::new().exact_title(Setting::get::<Branding>().await?.store_name));

    Ok(inertia::render(
        "Store/Index",
        props! {
            categories => summaries,
            featured,
            store_content => Setting::get::<StoreContent>().await?,
        },
    ))
}

/// The visible categories, for the storefront's navigation.
pub async fn navigation() -> laravel::Result<Vec<CategoryLink>> {
    let categories = Category::query()
        .filter(Category::is_visible.eq(true))
        .order_by(Category::sort_order)
        .order_by(Category::id)
        .get()
        .await?;

    Ok(categories
        .into_iter()
        .map(|category| CategoryLink {
            name: category.name,
            slug: category.slug,
        })
        .collect())
}

/// Admins may preview hidden categories and products; everyone else gets a `404`.
pub async fn is_previewer(auth: &Auth<User>) -> laravel::Result<bool> {
    auth.can(AdminPolicy::access, ()).await
}

/// The URL of a branding or catalog image: an upload on the `public` disk, or art bundled in
/// `public/` (a path starting with `/`), which is served as-is.
pub async fn public_url(path: Option<&str>) -> laravel::Result<Option<String>> {
    match path {
        Some(path) if images::is_bundled(path) => Ok(Some(path.to_owned())),
        Some(path) => Ok(Some(storage::disk("public")?.url(path).await?)),
        None => Ok(None),
    }
}

/// Marks a storefront page rendered from an admin's unpublished draft, linking back to the editor.
#[derive(Serialize)]
pub struct DraftPreview {
    pub edit_url: String,
}

#[derive(Serialize)]
pub struct CategoryLink {
    pub name: String,
    pub slug: String,
}

#[derive(Serialize)]
pub struct CategorySummary {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub image_url: Option<String>,
    pub products_count: u64,
    /// The cheapest listed product's monthly price.
    pub price_from: Option<Credits>,
    pub price_from_formatted: Option<String>,
}

impl CategorySummary {
    async fn new(category: &Category) -> laravel::Result<Self> {
        let price_from: Option<Credits> = category.products.min(Product::price_per_month);

        Ok(Self {
            id: category.id,
            name: category.name.clone(),
            slug: category.slug.clone(),
            description: category.description.clone(),
            icon: category.icon.clone(),
            image_url: public_url(category.image_path.as_deref()).await?,
            products_count: category.products.count(),
            price_from,
            price_from_formatted: price_from.map(Credits::formatted),
        })
    }
}

/// A product as the storefront's cards show it.
#[derive(Serialize)]
pub struct ProductCard {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub short_description: Option<String>,
    pub badge: Option<String>,
    pub price_per_month: Credits,
    pub price_per_month_formatted: String,
    /// The monthly price spread over a 730-hour month, rounded down, for display.
    pub price_per_hour_formatted: String,
    pub memory_mb: u32,
    pub cpu_percent: u32,
    pub disk_mb: u32,
    pub ports: u32,
    pub backups: u32,
    pub in_stock: bool,
    pub category_slug: String,
    pub category_name: String,
    pub category_icon: Option<String>,
}

impl ProductCard {
    pub fn new(product: &Product, category: &Category) -> Self {
        Self {
            id: product.id,
            name: product.name.clone(),
            slug: product.slug.clone(),
            short_description: product.short_description.clone(),
            badge: product.badge.clone(),
            price_per_month: product.price_per_month,
            price_per_month_formatted: product.price_per_month.formatted(),
            price_per_hour_formatted: prorated_cost(product.price_per_month, 60 * 60).formatted(),
            memory_mb: product.limits.memory_mb,
            cpu_percent: product.limits.cpu_percent,
            disk_mb: product.limits.disk_mb,
            ports: product.limits.port_limit,
            backups: product.limits.backup_limit,
            in_stock: product.is_in_stock(),
            category_slug: category.slug.clone(),
            category_name: category.name.clone(),
            category_icon: category.icon.clone(),
        }
    }
}
