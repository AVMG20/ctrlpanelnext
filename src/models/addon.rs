use laravel::model::{BelongsToMany, Faker, IntoCreate, Joined, create, factory, join_row, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::billing::Credits;
use crate::models::Product;

/// The server limit an addon raises. Plans set memory, CPU, and disk, so addons only sell extras.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AddonResource {
    Ports,
    Backups,
}

/// How a product's order page offers an addon: a switch for one unit, or a quantity stepper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AddonDisplay {
    Toggle,
    #[default]
    Quantity,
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
    /// The monthly price of one unit, unless a product sets its own.
    pub price_per_month: Credits,
    /// How many units a server may have, unless a product sets its own.
    #[default]
    pub max_quantity: u32,
    #[default]
    pub is_active: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub products: BelongsToMany<Product, AddonOffer>,
}

impl Addon {
    /// How a product offers the addon when the admin hasn't chosen: a switch when only one unit
    /// may be bought.
    pub fn default_display(&self) -> AddonDisplay {
        if self.max_quantity == 1 {
            AddonDisplay::Toggle
        } else {
            AddonDisplay::Quantity
        }
    }
}

/// The terms a product offers an addon on, kept on the `addon_product` pivot.
#[join_row(table = "addon_product")]
pub struct AddonOffer {
    #[default]
    pub display: AddonDisplay,
    /// Overrides the addon's own maximum on this product.
    pub max_quantity: Option<u32>,
    /// Overrides the addon's own unit price on this product.
    pub price_per_month: Option<Credits>,
}

/// An addon together with the terms a product offers it on.
pub type OfferedAddon = Joined<Addon, AddonOffer>;

impl AddonOffer {
    /// The most units a customer may add: one for a toggle, else the product's or the addon's cap.
    pub fn max_quantity_of(&self, addon: &Addon) -> u32 {
        match self.display {
            AddonDisplay::Toggle => 1,
            AddonDisplay::Quantity => self.max_quantity.unwrap_or(addon.max_quantity),
        }
    }

    /// The monthly price of one unit on this product.
    pub fn price_of(&self, addon: &Addon) -> Credits {
        self.price_per_month.unwrap_or(addon.price_per_month)
    }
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
