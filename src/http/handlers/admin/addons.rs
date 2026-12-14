use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, joined, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde::Serialize;

use crate::billing::Credits;
use crate::models::{Addon, AddonOffer, AddonResource, AdminPolicy, Product};
use crate::store;

#[laravel::input(fills = Addon)]
pub struct AddonForm {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(
        required,
        max_length(255),
        regex(r"\A[a-z0-9]+(-[a-z0-9]+)*\z").message("The slug may only contain letters, numbers, and dashes."),
    )]
    pub slug: String,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    pub resource: AddonResource,
    #[validate(required, min_value(1), max_value(1_048_576), label = "amount per unit")]
    pub amount: u32,
    #[fill(skip)]
    #[validate(
        required,
        decimal(0, 3),
        min_value(0),
        max_value(1_000_000_000),
        label = "monthly price"
    )]
    pub price_per_month: Decimal,
    #[validate(required, min_value(1), max_value(1000), label = "maximum quantity")]
    pub max_quantity: u32,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    #[validate(min_value(0), max_value(100_000))]
    pub sort_order: i32,
    #[fill(skip)]
    #[serde(default)]
    #[validate(bail, max_items(500), distinct, each(exists(Product::id)))]
    pub product_ids: Vec<u64>,
}

impl ValidatesRequest for AddonForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.can(AdminPolicy::access, ()).await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let mut unique = Rule::unique(Addon::slug);
        if request.route("addon").is_some() {
            unique = unique.ignore(request.model::<Addon>("addon").await?.id);
        }

        Ok(rules.field("slug", [unique]))
    }
}

pub async fn index() -> laravel::Result<Page> {
    let addons = Addon::query()
        .with_count(Addon::products)
        .order_by(Addon::sort_order)
        .order_by(Addon::id)
        .get()
        .await?;

    Ok(inertia::render(
        "Admin/Addons/Index",
        props! { addons => addons.iter().map(AddonRow::from).collect::<Vec<_>>() },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    head::merge(Head::new().title("New addon"));

    Ok(inertia::render(
        "Admin/Addons/Form",
        props! { addon => None::<AddonDetails>, products => product_choices().await? },
    ))
}

pub async fn store(Valid(form): Valid<AddonForm>) -> laravel::Result<Redirect> {
    let addon = create!(Addon {
        price_per_month: store::credits(&form.price_per_month),
        ..&form
    })
    .await?;
    offer_on(&addon, &form.product_ids).await?;

    inertia::flash("success", format!("{} was created.", addon.name))?;

    Ok(redirect!(index))
}

pub async fn edit(addon: Addon) -> laravel::Result<Page> {
    head::merge(Head::new().title(format!("Edit {}", addon.name)));

    let product_ids = addon
        .products()
        .query()
        .get()
        .await?
        .iter()
        .map(|product| product.id)
        .collect();

    Ok(inertia::render(
        "Admin/Addons/Form",
        props! {
            addon => AddonDetails {
                price_per_month_formatted: addon.price_per_month.formatted(),
                addon,
                product_ids,
            },
            products => product_choices().await?,
        },
    ))
}

pub async fn update(mut addon: Addon, Valid(form): Valid<AddonForm>) -> laravel::Result<Redirect> {
    update!(addon {
        price_per_month: store::credits(&form.price_per_month),
        ..&form
    })
    .await?;
    offer_on(&addon, &form.product_ids).await?;

    inertia::flash("success", format!("{} was saved.", addon.name))?;

    Ok(redirect!(index))
}

/// Servers keep a snapshot of the addons they were bought with, so deleting one only stops it
/// from being sold.
pub async fn destroy(addon: Addon) -> laravel::Result<Redirect> {
    let name = addon.name.clone();
    addon.delete().await?;

    inertia::flash("success", format!("{name} was deleted."))?;

    Ok(redirect!(index))
}

/// Offers the addon on exactly these products. Products that already offer it keep their own
/// terms, and newly added ones show it the addon's default way.
async fn offer_on(addon: &Addon, product_ids: &[u64]) -> laravel::Result<()> {
    let changes = addon.products().sync(product_ids).await?;

    for product_id in changes.attached {
        addon
            .products()
            .update_join_row(
                product_id,
                joined!(AddonOffer {
                    display: addon.default_display()
                }),
            )
            .await?;
    }

    Ok(())
}

async fn product_choices() -> laravel::Result<Vec<ProductChoice>> {
    let products = Product::query()
        .with(Product::category)
        .order_by(Product::category_id)
        .order_by(Product::sort_order)
        .order_by(Product::id)
        .get()
        .await?;

    Ok(products
        .into_iter()
        .map(|product| ProductChoice {
            id: product.id,
            category: product.category.name.clone(),
            name: product.name,
        })
        .collect())
}

#[derive(Serialize)]
struct AddonRow {
    id: u64,
    name: String,
    slug: String,
    resource: AddonResource,
    amount: u32,
    price_per_month: Credits,
    price_per_month_formatted: String,
    max_quantity: u32,
    is_active: bool,
    products_count: u64,
}

impl From<&Addon> for AddonRow {
    fn from(addon: &Addon) -> Self {
        Self {
            id: addon.id,
            name: addon.name.clone(),
            slug: addon.slug.clone(),
            resource: addon.resource,
            amount: addon.amount,
            price_per_month: addon.price_per_month,
            price_per_month_formatted: addon.price_per_month.formatted(),
            max_quantity: addon.max_quantity,
            is_active: addon.is_active,
            products_count: addon.products.count(),
        }
    }
}

#[derive(Serialize)]
struct AddonDetails {
    #[serde(flatten)]
    addon: Addon,
    price_per_month_formatted: String,
    product_ids: Vec<u64>,
}

#[derive(Serialize)]
struct ProductChoice {
    id: u64,
    name: String,
    category: String,
}
