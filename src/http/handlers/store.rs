pub mod categories;
pub mod products;

use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::billing::Credits;
use crate::models::{Category, Product, Setting};
use crate::settings::Branding;

pub async fn index() -> laravel::Result<Page> {
    let categories = Category::query()
        .filter(Category::is_visible.eq(true))
        .with_count(Category::products.query(|products| products.filter(Product::is_listed())))
        .order_by(Category::sort_order)
        .order_by(Category::id)
        .get()
        .await?
        .iter()
        .map(CategorySummary::from)
        .collect::<Vec<_>>();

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
        .map(|product| ProductCard::new(product, &product.category.slug))
        .collect::<Vec<_>>();

    head::merge(Head::new().exact_title(Setting::get::<Branding>().await?.store_name));

    Ok(inertia::render("Store/Index", props! { categories, featured }))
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
    pub products_count: u64,
}

impl From<&Category> for CategorySummary {
    fn from(category: &Category) -> Self {
        Self {
            id: category.id,
            name: category.name.clone(),
            slug: category.slug.clone(),
            description: category.description.clone(),
            icon: category.icon.clone(),
            products_count: category.products.count(),
        }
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
    pub memory_mb: u32,
    pub cpu_percent: u32,
    pub disk_mb: u32,
    pub category_slug: String,
}

impl ProductCard {
    pub fn new(product: &Product, category_slug: &str) -> Self {
        Self {
            id: product.id,
            name: product.name.clone(),
            slug: product.slug.clone(),
            short_description: product.short_description.clone(),
            badge: product.badge.clone(),
            price_per_month: product.price_per_month,
            price_per_month_formatted: product.price_per_month.formatted(),
            memory_mb: product.limits.memory_mb,
            cpu_percent: product.limits.cpu_percent,
            disk_mb: product.limits.disk_mb,
            category_slug: category_slug.to_owned(),
        }
    }
}
