use std::collections::BTreeMap;

use laravel::prelude::*;
use serde::Serialize;

use crate::billing::pricing::{self, AddonChoice, OptionChoice, PricingError, Quote};
use crate::models::{Addon, Category, OfferedAddon, OptionKind, Product, ProductOption, ProductOptionValue};

/// What a customer configured on a product page, carried from the configurator to checkout in
/// the query string: `?options[<option id>]=<value id>&addons[<addon id>]=<quantity>`.
///
/// Options left out fall back to their default value, and addons left out aren't added.
#[laravel::query]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Selection {
    #[default]
    pub options: BTreeMap<u64, u64>,
    #[default]
    pub addons: BTreeMap<u64, u32>,
}

impl Selection {
    /// The selection as a query string (without the `?`), in the format [`Query<Selection>`] reads.
    pub fn to_query(&self) -> String {
        let options = self
            .options
            .iter()
            .map(|(option, value)| format!("options%5B{option}%5D={value}"));
        let addons = self
            .addons
            .iter()
            .filter(|(_, quantity)| **quantity > 0)
            .map(|(addon, quantity)| format!("addons%5B{addon}%5D={quantity}"));

        options.chain(addons).collect::<Vec<_>>().join("&")
    }
}

/// Why a selection can't be ordered. Shown to the customer, and answered with a `422`.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SelectionError {
    #[error("This product isn't available.")]
    Unavailable,
    #[error("This product is out of stock.")]
    OutOfStock,
    #[error("That option doesn't belong to this product.")]
    UnknownOption,
    #[error("That choice isn't available for {option}.")]
    UnknownValue { option: String },
    #[error("Choose a value for {option}.")]
    MissingOption { option: String },
    #[error("That addon isn't available for this product.")]
    UnknownAddon,
    #[error("At most {max} of the {addon} addon may be added.")]
    TooManyAddons { addon: String, max: u32 },
}

/// A product together with everything a customer may choose for it.
pub struct Offer {
    pub product: Product,
    pub category: Category,
    /// The product's options in display order, with their values loaded in display order.
    pub options: Vec<ProductOption>,
    /// The active addons offered on the product with the product's terms, in display order.
    pub addons: Vec<OfferedAddon>,
}

impl Offer {
    pub async fn load(product: Product) -> laravel::Result<Self> {
        let category = Category::find_or_fail(product.category_id).await?;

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
            .joined()
            .query(|addons| {
                addons
                    .filter(Addon::is_active.eq(true))
                    .order_by(Addon::sort_order)
                    .order_by(Addon::id)
            })
            .get()
            .await?;

        Ok(Self {
            product,
            category,
            options,
            addons,
        })
    }

    /// Whether customers can see the product: it and its category are both visible.
    pub fn is_listed(&self) -> bool {
        self.product.is_visible && self.category.is_visible
    }

    /// Validates a selection for ordering: the product must be listed and in stock, and every
    /// choice must be one the product offers.
    pub fn resolve(&self, selection: &Selection) -> Result<ConfiguredProduct<'_>, SelectionError> {
        if !self.is_listed() {
            return Err(SelectionError::Unavailable);
        }

        if !self.product.is_in_stock() {
            return Err(SelectionError::OutOfStock);
        }

        self.configure(selection)
    }

    /// Applies a selection's choices without checking whether the product is on sale, so admins
    /// can preview hidden products.
    pub fn configure(&self, selection: &Selection) -> Result<ConfiguredProduct<'_>, SelectionError> {
        if selection
            .options
            .keys()
            .any(|id| !self.options.iter().any(|option| option.id == *id))
        {
            return Err(SelectionError::UnknownOption);
        }

        if selection
            .addons
            .iter()
            .any(|(id, quantity)| *quantity > 0 && !self.addons.iter().any(|addon| addon.id == *id))
        {
            return Err(SelectionError::UnknownAddon);
        }

        let mut options = Vec::with_capacity(self.options.len());
        for option in &self.options {
            if let Some(value) = chosen_value(option, selection.options.get(&option.id))? {
                options.push(OptionChoice { option, value });
            }
        }

        let mut addons = Vec::new();
        for addon in &self.addons {
            let quantity = selection.addons.get(&addon.id).copied().unwrap_or(0);
            let max = addon.join.max_quantity_of(addon);

            if quantity > max {
                return Err(SelectionError::TooManyAddons {
                    addon: addon.name.clone(),
                    max,
                });
            }

            if quantity > 0 {
                addons.push(AddonChoice { addon, quantity });
            }
        }

        Ok(ConfiguredProduct {
            product: &self.product,
            options,
            addons,
        })
    }
}

/// The value chosen for an option: the selected one, else the option's default, else (for a
/// required option or a toggle, which is always off or on) its first value.
fn chosen_value<'a>(
    option: &'a ProductOption,
    selected: Option<&u64>,
) -> Result<Option<&'a ProductOptionValue>, SelectionError> {
    let mut values = option.values.iter();

    let value = match selected {
        Some(id) => Some(
            values
                .find(|value| value.id == *id)
                .ok_or_else(|| SelectionError::UnknownValue {
                    option: option.name.clone(),
                })?,
        ),
        None => match option.values.iter().find(|value| value.is_default) {
            Some(value) => Some(value),
            None if option.is_required || option.kind == OptionKind::Toggle => values.next(),
            None => None,
        },
    };

    if value.is_none() && option.is_required {
        return Err(SelectionError::MissingOption {
            option: option.name.clone(),
        });
    }

    Ok(value)
}

/// A product with a validated set of choices, ready to be priced or ordered.
pub struct ConfiguredProduct<'a> {
    pub product: &'a Product,
    pub options: Vec<OptionChoice<'a>>,
    pub addons: Vec<AddonChoice<'a>>,
}

impl ConfiguredProduct<'_> {
    pub fn quote(&self) -> Result<Quote, PricingError> {
        pricing::quote(self.product, &self.options, &self.addons)
    }

    /// The selection with every applied default spelled out.
    pub fn selection(&self) -> Selection {
        Selection {
            options: self
                .options
                .iter()
                .map(|choice| (choice.option.id, choice.value.id))
                .collect(),
            addons: self
                .addons
                .iter()
                .map(|choice| (choice.addon.id, choice.quantity))
                .collect(),
        }
    }
}
