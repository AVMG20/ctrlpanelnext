use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::billing::Credits;
use crate::models::Product;

/// How the order page shows an option: a dropdown, radio cards, or a switch between exactly two
/// values (the first is "off", the second "on").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OptionKind {
    #[default]
    Select,
    Radio,
    Toggle,
}

/// A configurable choice on a product, such as Minecraft's server software, that sets one of
/// the game template's variables.
#[model]
pub struct ProductOption {
    pub id: u64,
    pub product_id: u64,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub kind: OptionKind,
    /// The template variable the chosen value is written to.
    pub env_key: String,
    #[default]
    pub is_required: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[has_many]
    pub values: HasMany<ProductOptionValue>,
}

#[model]
pub struct ProductOptionValue {
    pub id: u64,
    pub product_option_id: u64,
    pub label: String,
    pub value: String,
    /// Added to the product's monthly price when chosen.
    #[default]
    pub price_per_month: Credits,
    #[default]
    pub is_default: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub product_option: BelongsTo<ProductOption>,
}

#[factory(ProductOption)]
pub struct ProductOptionFactory;

impl ProductOptionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductOption> {
        create!(ProductOption {
            product: Product::factory(),
            name: fake.words(2),
            env_key: fake.unique().alphanumeric(8).to_uppercase(),
        })
    }
}

#[factory(ProductOptionValue)]
pub struct ProductOptionValueFactory;

impl ProductOptionValueFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductOptionValue> {
        create!(ProductOptionValue {
            product_option: ProductOption::factory(),
            label: fake.word(),
            value: fake.unique().slug(),
        })
    }
}
