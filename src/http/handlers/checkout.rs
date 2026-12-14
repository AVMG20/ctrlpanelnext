//! Checkout for a configured product: the review page (`show`) and placing the order (`store`).

use std::collections::BTreeMap;

use laravel::cache;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::billing::pricing::{self, Quote};
use crate::billing::{self, Credits};
use crate::http::handlers::store::{self, ProductCard};
use crate::models::{GameTemplate, Product, Server, Setting, User};
use crate::settings::Billing;
use crate::store::{Offer, QuoteSummary, Selection, order};

/// How long a submitted order key is remembered, so a double submission can't order twice.
const ORDER_KEY_MINUTES: i64 = 60;

#[laravel::input]
#[validate(authenticated)]
pub struct NewOrder {
    #[validate(required, max_length(64))]
    pub name: String,
    /// Generated when the checkout page renders; the same key is only ever ordered once.
    pub order_key: Uuid,
    #[serde(default)]
    pub options: BTreeMap<u64, u64>,
    #[serde(default)]
    pub addons: BTreeMap<u64, u32>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    product: Product,
    Query(selection): Query<Selection>,
) -> laravel::Result<Page> {
    let offer = Offer::load(product).await?;
    laravel::abort_unless(offer.is_listed(), 404)?;

    let (configured, quote, selection_error) = match offer.resolve(&selection) {
        Ok(configured) => match configured.quote() {
            Ok(quote) => (Some(configured), Some(quote), None),
            Err(error) => (None, None, Some(error.to_string())),
        },
        Err(error) => (None, None, Some(error.to_string())),
    };
    let template = GameTemplate::find_or_fail(offer.product.game_template_id).await?;
    let costs = match &quote {
        Some(quote) => Some(Costs::new(&user, quote).await?),
        None => None,
    };

    head::merge(Head::new().title("Checkout"));

    Ok(inertia::render(
        "Checkout/Show",
        props! {
            product => ProductCard::new(&offer.product, &offer.category),
            game => template.name,
            game_image => store::public_url(offer.category.image_path.as_deref()).await?,
            selection => configured.map(|configured| configured.selection()).unwrap_or(selection),
            selection_error,
            quote => quote.as_ref().map(|quote| QuoteSummary::new(&offer.product, quote)),
            costs,
            default_name => offer.product.name.clone(),
            order_key => laravel::str::uuid(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    product: Product,
    Valid(input): Valid<NewOrder>,
) -> laravel::Result<Redirect> {
    let key = format!("checkout:{}:{}", user.id, input.order_key);

    if !cache::add(&key, String::new(), ORDER_KEY_MINUTES.minutes()).await? {
        return Ok(match cache::get::<String>(&key).await? {
            Some(uuid) if !uuid.is_empty() => Redirect::to(format!("/servers/{uuid}")),
            _ => Redirect::back(),
        });
    }

    match place(&user, product, input).await {
        Ok(server) => {
            cache::put(&key, server.uuid.to_string(), ORDER_KEY_MINUTES.minutes()).await?;
            inertia::flash("success", format!("{} is being set up.", server.name))?;

            Ok(Redirect::to(format!("/servers/{}", server.uuid)))
        }
        Err(error) => {
            cache::forget(&key).await?;
            Err(error)
        }
    }
}

/// Re-checks the selection and re-quotes on the server, so the price charged is the current one.
async fn place(user: &User, product: Product, input: NewOrder) -> laravel::Result<Server> {
    let offer = Offer::load(product).await?;
    let selection = Selection {
        options: input.options,
        addons: input.addons,
    };
    let configured = offer.resolve(&selection).map_err(invalid_selection)?;
    let quote = configured.quote().map_err(invalid_selection)?;

    order::place(user, &configured, &quote, input.name.trim()).await
}

/// A selection that can't be ordered, as a validation error the checkout form shows.
fn invalid_selection(error: impl ToString) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("selection", error.to_string());

    errors.into()
}

/// What ordering costs the customer now, and what their balance is afterwards.
#[derive(Serialize)]
struct Costs {
    first_hour_formatted: String,
    due_now: Credits,
    due_now_formatted: String,
    required_formatted: String,
    balance_formatted: String,
    balance_after_formatted: String,
    can_afford: bool,
    shortfall_formatted: Option<String>,
}

impl Costs {
    async fn new(user: &User, quote: &Quote) -> laravel::Result<Self> {
        let settings = Setting::get::<Billing>().await?;
        let first_hour = pricing::prorated_cost(quote.monthly, 60 * 60);
        let due_now = quote.setup_fee + first_hour;
        let required = billing::required_balance(quote, &settings);
        let can_afford = billing::can_afford(user, quote).await?;

        Ok(Self {
            first_hour_formatted: first_hour.formatted(),
            due_now,
            due_now_formatted: due_now.formatted(),
            required_formatted: required.formatted(),
            balance_formatted: user.balance.formatted(),
            balance_after_formatted: (user.balance - due_now).formatted(),
            can_afford,
            shortfall_formatted: (!can_afford).then(|| (required - user.balance).formatted()),
        })
    }
}
