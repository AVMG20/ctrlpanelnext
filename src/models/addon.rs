use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::billing::Credits;
use crate::models::Product;

/// The server limit an addon raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AddonResource {
    MemoryMb,
    DiskMb,
    CpuPercent,
    Ports,
    Backups,
}

/// An upsell bought per unit on top of a product, such as an extra backup slot.
#[model]
pub struct Addon {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub resource: AddonResource,
    /// How much of the resource one unit adds.
    pub amount: u32,
    /// The monthly price of one unit.
    pub price_per_month: Credits,
    #[default]
    pub max_quantity: u32,
    #[default]
    pub is_active: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub products: BelongsToMany<Product>,
}

#[factory(Addon)]
pub struct AddonFactory;

impl AddonFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Addon> {
        create!(Addon {
            name: fake.words(2),
            slug: fake.unique().slug(),
            resource: AddonResource::Backups,
            amount: 1u32,
            price_per_month: Credits::from_credits(1),
        })
    }
}
