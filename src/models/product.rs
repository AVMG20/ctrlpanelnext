use laravel::db::Condition;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::billing::Credits;
use crate::models::{Addon, AddonOffer, Category, GameTemplate, Limits, ProductOption};

#[model]
pub struct Product {
    pub id: u64,
    pub category_id: u64,
    pub game_template_id: u64,
    pub name: String,
    pub slug: String,
    pub short_description: Option<String>,
    /// Admin-authored HTML shown above the product's configurator.
    pub content_before: Option<String>,
    /// Admin-authored HTML shown below the product's configurator.
    pub content_after: Option<String>,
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
