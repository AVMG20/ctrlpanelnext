use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::billing::Credits;
use crate::http::handlers::store::{self, ProductCard};
use crate::models::{Addon, AddonResource, Category, OptionKind, Product, ProductOption, Setting, User};
use crate::settings::StoreContent;
use crate::store::{Offer, QuoteSummary, Selection};

/// The product configurator. The page reloads its `quote` with the customer's choices in the
/// query string, so the price shown always comes from the server's pricing.
pub async fn show(
    auth: Auth<User>,
    category: Category,
    product: Product,
    Query(selection): Query<Selection>,
) -> laravel::Result<Page> {
    let offer = Offer::load(product).await?;
    let is_preview = !offer.is_listed();

    laravel::abort_if(is_preview && !store::is_previewer(&auth).await?, 404)?;

    let (configured, selection_error) = match offer.configure(&selection) {
        Ok(configured) => (Some(configured), None),
        Err(error) => (offer.configure(&Selection::default()).ok(), Some(error.to_string())),
    };
    let quote = match &configured {
        Some(configured) => Some(QuoteSummary::new(&offer.product, &configured.quote()?)),
        None => None,
    };
    let selection = configured.map(|configured| configured.selection()).unwrap_or_default();

    let mut meta = Head::new().title(&offer.product.name);
    if let Some(description) = &offer.product.short_description {
        meta = meta.description(description);
    }
    head::merge(meta);

    Ok(inertia::render(
        "Store/Product",
        props! {
            product => ProductPage::new(&offer),
            category => CategoryCrumb { name: category.name, slug: category.slug },
            categories => store::navigation().await?,
            store_content => Setting::get::<StoreContent>().await?,
            selection,
            selection_error,
            quote,
            is_preview,
        },
    ))
}

#[derive(Serialize)]
struct CategoryCrumb {
    name: String,
    slug: String,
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
    databases: Option<u32>,
    options: Vec<OptionPage>,
    addons: Vec<AddonPage>,
}

impl ProductPage {
    fn new(offer: &Offer) -> Self {
        let product = &offer.product;

        Self {
            card: ProductCard::new(product, &offer.category.slug),
            content_before: product.content_before.clone(),
            content_after: product.content_after.clone(),
            setup_fee: product.setup_fee,
            setup_fee_formatted: product.setup_fee.formatted(),
            swap_mb: product.limits.swap_mb,
            databases: product.limits.database_limit,
            options: offer.options.iter().map(OptionPage::from).collect(),
            addons: offer.addons.iter().map(AddonPage::from).collect(),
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
