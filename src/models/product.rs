use laravel::db::{self, Condition};
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::billing::Credits;
use crate::models::{Addon, AddonDisplay, AddonOffer, AdminPolicy, Category, GameTemplate, Limits, ProductOption};
use crate::store;

#[model]
pub struct Product {
    pub id: u64,
    pub category_id: u64,
    pub game_template_id: u64,
    pub name: String,
    pub slug: String,
    pub short_description: Option<String>,
    /// A short highlight such as "Popular".
    pub badge: Option<String>,
    #[embed(prefix = "")]
    pub limits: Limits,
    pub price_per_month: Credits,
    #[default]
    pub setup_fee: Credits,
    #[default]
    pub is_visible: bool,
    #[default]
    pub is_featured: bool,
    /// How many more may be sold, or `None` for unlimited.
    pub stock: Option<i32>,
    #[default]
    pub sort_order: i32,
    /// Unpublished edits from the admin form. Customers only ever see the columns above.
    #[serde(skip_serializing)]
    pub draft: Option<ProductDraft>,
    pub draft_saved_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub category: BelongsTo<Category>,
    #[belongs_to]
    pub game_template: BelongsTo<GameTemplate>,
    #[has_many]
    pub options: HasMany<ProductOption>,
    #[belongs_to_many]
    pub addons: BelongsToMany<Addon, AddonOffer>,
}

impl Product {
    /// Products the storefront shows.
    pub fn is_listed() -> Condition {
        Product::is_visible.eq(true)
    }

    pub fn is_in_stock(&self) -> bool {
        self.stock.is_none_or(|stock| stock > 0)
    }

    /// The product as publishing its draft would show it, for the admin's preview. Its category
    /// and slug stay, so the preview's links keep working, and half-typed numbers keep their
    /// published value.
    pub fn with_draft_applied(mut self) -> Self {
        let Some(draft) = self.draft.take() else {
            return self;
        };

        if let Some(name) = draft.name.filter(|name| !name.trim().is_empty()) {
            self.name = name;
        }
        self.short_description = draft.short_description;
        self.badge = draft.badge;
        self.is_visible = draft.is_visible;
        self.is_featured = draft.is_featured;
        self.stock = draft.stock;

        let limits = &mut self.limits;
        limits.memory_mb = draft.memory_mb.unwrap_or(limits.memory_mb);
        limits.cpu_percent = draft.cpu_percent.unwrap_or(limits.cpu_percent);
        limits.disk_mb = draft.disk_mb.unwrap_or(limits.disk_mb);
        limits.swap_mb = draft.swap_mb.unwrap_or(limits.swap_mb);
        limits.port_limit = draft.port_limit.unwrap_or(limits.port_limit);
        limits.backup_limit = draft.backup_limit.unwrap_or(limits.backup_limit);
        limits.database_limit = draft.database_limit;

        self.price_per_month = draft_credits(draft.price_per_month.as_deref()).unwrap_or(self.price_per_month);
        self.setup_fee = draft_credits(draft.setup_fee.as_deref()).unwrap_or(self.setup_fee);

        self
    }
}

/// The product form as the admin left it, autosaved while they edit. A work in progress, so it
/// only checks types and lengths, and keeps prices as typed; saving the form validates it in full
/// and publishes it.
#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
#[derive(Clone, Debug, PartialEq, Serialize, db::Json)]
pub struct ProductDraft {
    pub category_id: Option<u64>,
    pub game_template_id: Option<u64>,
    #[validate(max_length(255))]
    pub name: Option<String>,
    #[transform(lowercase)]
    #[validate(max_length(255))]
    pub slug: Option<String>,
    #[validate(max_length(500))]
    pub short_description: Option<String>,
    #[validate(max_length(32))]
    pub badge: Option<String>,
    #[serde(default)]
    pub is_visible: bool,
    #[serde(default)]
    pub is_featured: bool,
    #[validate(min_value(0), label = "stock")]
    pub stock: Option<i32>,
    #[validate(min_value(0), max_value(100_000))]
    pub sort_order: Option<i32>,
    #[validate(max_value(1_048_576), label = "memory")]
    pub memory_mb: Option<u32>,
    #[validate(max_value(25_600), label = "CPU")]
    pub cpu_percent: Option<u32>,
    #[validate(max_value(10_485_760), label = "disk")]
    pub disk_mb: Option<u32>,
    #[validate(max_value(1_048_576), label = "swap")]
    pub swap_mb: Option<u32>,
    #[validate(max_value(100), label = "ports")]
    pub port_limit: Option<u32>,
    #[validate(max_value(1000), label = "backups")]
    pub backup_limit: Option<u32>,
    #[validate(max_value(1000), label = "databases")]
    pub database_limit: Option<u32>,
    #[validate(max_length(32), label = "monthly price")]
    pub price_per_month: Option<String>,
    #[validate(max_length(32), label = "setup fee")]
    pub setup_fee: Option<String>,
    #[serde(default)]
    #[validate(max_items(100))]
    pub addons: Vec<AddonTermsDraft>,
    #[serde(default)]
    #[validate(max_items(100))]
    pub options: Vec<OptionTermsDraft>,
}

impl ProductDraft {
    /// Applies the draft's option terms to the product's options, for the preview.
    pub fn apply_options(&self, options: &mut [ProductOption]) {
        for option in options {
            if let Some(terms) = self.options.iter().find(|terms| terms.env_key == option.env_key) {
                terms.apply(option);
            }
        }
    }
}

/// An addon the draft offers, with its terms as typed.
#[laravel::input]
#[derive(Clone, Debug, PartialEq, Serialize, db::Json)]
pub struct AddonTermsDraft {
    pub addon_id: u64,
    pub display: AddonDisplay,
    #[validate(max_value(1000), label = "maximum quantity")]
    pub max_quantity: Option<u32>,
    #[validate(max_length(32), label = "monthly price")]
    pub price_per_month: Option<String>,
}

impl AddonTermsDraft {
    /// The terms as the preview offers them; a price that isn't a valid amount yet falls back to
    /// the addon's own.
    pub fn offer(&self) -> AddonOffer {
        AddonOffer {
            display: self.display,
            max_quantity: match self.display {
                AddonDisplay::Toggle => None,
                AddonDisplay::Quantity => self.max_quantity.filter(|max| *max > 0),
            },
            price_per_month: draft_credits(self.price_per_month.as_deref()),
        }
    }
}

/// How the draft sells one of the template's order options, with surcharges as typed.
#[laravel::input]
#[derive(Clone, Debug, PartialEq, Serialize, db::Json)]
pub struct OptionTermsDraft {
    #[validate(max_length(255))]
    pub env_key: String,
    #[serde(default)]
    pub is_offered: bool,
    #[validate(max_length(255))]
    pub default: Option<String>,
    #[serde(default)]
    #[validate(max_items(500))]
    pub choices: Vec<ChoiceTermsDraft>,
}

#[laravel::input]
#[derive(Clone, Debug, PartialEq, Serialize, db::Json)]
pub struct ChoiceTermsDraft {
    #[validate(max_length(255))]
    pub value: String,
    #[serde(default)]
    pub is_offered: bool,
    #[validate(max_length(32), label = "surcharge")]
    pub price_per_month: Option<String>,
}

impl OptionTermsDraft {
    /// An empty surcharge is none, and one that isn't a valid amount yet keeps the published one.
    fn apply(&self, option: &mut ProductOption) {
        option.is_offered = option.is_required || self.is_offered;

        for value in option.values.iter_mut() {
            let Some(terms) = self.choices.iter().find(|terms| terms.value == value.value) else {
                continue;
            };

            value.is_offered = terms.is_offered;
            value.is_default = self.default.as_deref() == Some(value.value.as_str());
            value.price_per_month = match terms.price_per_month.as_deref().map(str::trim) {
                None | Some("") => Credits::ZERO,
                typed => draft_credits(typed).unwrap_or(value.price_per_month),
            };
        }
    }
}

/// A credit amount from a draft, if it's a valid one yet.
fn draft_credits(amount: Option<&str>) -> Option<Credits> {
    let amount: Decimal = amount?.trim().parse().ok()?;

    (amount >= Decimal::from(0) && amount <= Decimal::from(1_000_000_000)).then(|| store::credits(&amount))
}

#[factory(Product)]
pub struct ProductFactory;

impl ProductFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Product> {
        create!(Product {
            category: Category::factory(),
            game_template: GameTemplate::factory(),
            name: fake.words(2),
            slug: fake.unique().slug(),
            limits: (Limits {
                memory_mb: 2048,
                cpu_percent: 100,
                disk_mb: 10_240,
                swap_mb: 0,
                port_limit: 1,
                backup_limit: 1,
                database_limit: None,
            }),
            price_per_month: Credits::from_credits(5),
        })
    }

    pub fn hidden(self) -> Self {
        self.state(|product, _| product.is_visible(false))
    }

    pub fn featured(self) -> Self {
        self.state(|product, _| product.is_featured(true))
    }
}
