use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::billing::Credits;
use crate::http::handlers::store::{self, DraftPreview, ProductCard};
use crate::models::{
    AddonDisplay, AddonResource, Category, OfferedAddon, OptionKind, Product, ProductOption, Setting, User,
};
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

    laravel::abort_if(!offer.is_listed() && !store::is_previewer(&auth).await?, 404)?;

    page(offer, category, &selection, None).await
}

/// The configurator page, for customers or, with a [`DraftPreview`], for the admin editing the
/// product. Products customers can't see are shown to admins as a preview.
pub async fn page(
    offer: Offer,
    category: Category,
    selection: &Selection,
    draft_preview: Option<DraftPreview>,
) -> laravel::Result<Page> {
    let is_preview = !offer.is_listed();

    let (configured, selection_error) = match offer.configure(selection) {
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
            category => CategoryCrumb::new(category).await?,
            categories => store::navigation().await?,
            store_content => Setting::get::<StoreContent>().await?,
            selection,
            selection_error,
            quote,
            is_preview,
            draft_preview,
        },
    ))
}

/// The product's category, for the breadcrumb and the header's banner.
#[derive(Serialize)]
struct CategoryCrumb {
    name: String,
    slug: String,
    icon: Option<String>,
    image_url: Option<String>,
}

impl CategoryCrumb {
    async fn new(category: Category) -> laravel::Result<Self> {
        Ok(Self {
            image_url: store::public_url(category.image_path.as_deref()).await?,
            name: category.name,
            slug: category.slug,
            icon: category.icon,
        })
    }
}

#[derive(Serialize)]
struct ProductPage {
    #[serde(flatten)]
    card: ProductCard,
    setup_fee: Credits,
    setup_fee_formatted: String,
    swap_mb: u32,
    options: Vec<OptionPage>,
    addons: Vec<AddonPage>,
}

impl ProductPage {
    fn new(offer: &Offer) -> Self {
        let product = &offer.product;

        Self {
            card: ProductCard::new(product, &offer.category),
            setup_fee: product.setup_fee,
            setup_fee_formatted: product.setup_fee.formatted(),
            swap_mb: product.limits.swap_mb,
            options: offer.options.iter().map(OptionPage::from).collect(),
            addons: offer.addons.iter().map(AddonPage::from).collect(),
        }
    }
}

/// An option the product offers, with the choices it sells.
#[derive(Serialize)]
struct OptionPage {
    id: u64,
    name: String,
    description: Option<String>,
    #[serde(rename = "type")]
    kind: OptionKind,
    values: Vec<OptionValuePage>,
}

impl From<&ProductOption> for OptionPage {
    fn from(option: &ProductOption) -> Self {
        Self {
            id: option.id,
            name: option.name.clone(),
            description: option.description.clone(),
            kind: option.kind,
            values: option
                .sold_values()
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
    display: AddonDisplay,
    price_per_month: Credits,
    price_per_month_formatted: String,
    max_quantity: u32,
}

impl From<&OfferedAddon> for AddonPage {
    fn from(addon: &OfferedAddon) -> Self {
        let price_per_month = addon.join.price_of(addon);

        Self {
            id: addon.id,
            name: addon.name.clone(),
            description: addon.description.clone(),
            resource: addon.resource,
            amount: addon.amount,
            display: addon.join.display,
            price_per_month,
            price_per_month_formatted: price_per_month.formatted(),
            max_quantity: addon.join.max_quantity_of(addon),
        }
    }
}
