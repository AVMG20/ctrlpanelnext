use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::billing::Credits;
use crate::http::handlers::store::{self, ProductCard};
use crate::models::{Addon, AddonResource, Category, OptionKind, Product, ProductOption, ProductOptionValue};

pub async fn show(category: Category, product: Product) -> laravel::Result<Page> {
    laravel::abort_unless(category.is_visible && product.is_visible, 404)?;

    let options = product
        .options()
        .with(ProductOption::values.query(|values| {
            values
                .order_by(ProductOptionValue::sort_order)
                .order_by(ProductOptionValue::id)
        }))
        .order_by(ProductOption::sort_order)
        .order_by(ProductOption::id)
        .get()
        .await?;

    let addons = product
        .addons()
        .query()
        .filter(Addon::is_active.eq(true))
        .order_by(Addon::sort_order)
        .order_by(Addon::id)
        .get()
        .await?;

    let mut meta = Head::new().title(&product.name);
    if let Some(description) = &product.short_description {
        meta = meta.description(description);
    }
    head::merge(meta);

    Ok(inertia::render(
        "Store/Product",
        props! {
            product => ProductPage::new(&product, &category, &options, &addons),
            category,
            categories => store::navigation().await?,
        },
    ))
}

#[derive(Serialize)]
struct ProductPage {
    #[serde(flatten)]
    card: ProductCard,
    content_before: Option<String>,
    content_after: Option<String>,
    setup_fee: Credits,
    setup_fee_formatted: String,
    swap_mb: u32,
    ports: u32,
    backups: u32,
    databases: Option<u32>,
    in_stock: bool,
    options: Vec<OptionPage>,
    addons: Vec<AddonPage>,
}

impl ProductPage {
    fn new(product: &Product, category: &Category, options: &[ProductOption], addons: &[Addon]) -> Self {
        Self {
            card: ProductCard::new(product, &category.slug),
            content_before: product.content_before.clone(),
            content_after: product.content_after.clone(),
            setup_fee: product.setup_fee,
            setup_fee_formatted: product.setup_fee.formatted(),
            swap_mb: product.limits.swap_mb,
            ports: product.limits.port_limit,
            backups: product.limits.backup_limit,
            databases: product.limits.database_limit,
            in_stock: product.is_in_stock(),
            options: options.iter().map(OptionPage::from).collect(),
            addons: addons.iter().map(AddonPage::from).collect(),
        }
    }
}

#[derive(Serialize)]
struct OptionPage {
    id: u64,
    name: String,
    description: Option<String>,
    #[serde(rename = "type")]
    kind: OptionKind,
    required: bool,
    values: Vec<OptionValuePage>,
}

impl From<&ProductOption> for OptionPage {
    fn from(option: &ProductOption) -> Self {
        Self {
            id: option.id,
            name: option.name.clone(),
            description: option.description.clone(),
            kind: option.kind,
            required: option.is_required,
            values: option
                .values
                .iter()
                .map(|value| OptionValuePage {
                    id: value.id,
                    label: value.label.clone(),
                    value: value.value.clone(),
                    price_per_month: value.price_per_month,
                    price_per_month_formatted: value.price_per_month.formatted(),
                    is_default: value.is_default,
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct OptionValuePage {
    id: u64,
    label: String,
    value: String,
    price_per_month: Credits,
    price_per_month_formatted: String,
    is_default: bool,
}

#[derive(Serialize)]
struct AddonPage {
    id: u64,
    name: String,
    description: Option<String>,
    resource: AddonResource,
    amount: u32,
    price_per_month: Credits,
    price_per_month_formatted: String,
    max_quantity: u32,
}

impl From<&Addon> for AddonPage {
    fn from(addon: &Addon) -> Self {
        Self {
            id: addon.id,
            name: addon.name.clone(),
            description: addon.description.clone(),
            resource: addon.resource,
            amount: addon.amount,
            price_per_month: addon.price_per_month,
            price_per_month_formatted: addon.price_per_month.formatted(),
            max_quantity: addon.max_quantity,
        }
    }
}
