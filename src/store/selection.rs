use std::collections::BTreeMap;

use serde::Serialize;

use crate::billing::pricing::{self, AddonChoice, OptionChoice, PricingError, Quote};
use crate::models::{Addon, Category, OfferedAddon, Product, ProductOption, ProductOptionValue};

/// What a customer configured on a product page, carried from the configurator to checkout in
/// the query string: `?options[<option id>]=<value id>&addons[<addon id>]=<quantity>`.
///
/// Options left out fall back to the product's default choice, and addons left out aren't added.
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
    /// The options the product offers in display order, with their values loaded in display order.
    /// Only [`ProductOption::sold_values`] may be chosen.
    pub options: Vec<ProductOption>,
    /// The active addons offered on the product with the product's terms, in display order.
    pub addons: Vec<OfferedAddon>,
}

impl Offer {
    pub async fn load(product: Product) -> laravel::Result<Self> {
        let options = ProductOption::for_product(&product).await?;

        Self::with_options(product, options).await
    }

    /// The offer with the given options instead of the stored ones, such as a draft's, keeping
    /// those the product offers.
    pub async fn with_options(product: Product, mut options: Vec<ProductOption>) -> laravel::Result<Self> {
        let category = Category::find_or_fail(product.category_id).await?;
        options.retain(|option| option.is_offered);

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
            let value = chosen_value(option, selection.options.get(&option.id))?;
            options.push(OptionChoice { option, value });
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

/// The value chosen for an option: the selected one if the product sells it, else the product's
/// default, else its first sold value.
fn chosen_value<'a>(
    option: &'a ProductOption,
    selected: Option<&u64>,
) -> Result<&'a ProductOptionValue, SelectionError> {
    let value =
        match selected {
            Some(id) => Some(option.sold_values().find(|value| value.id == *id).ok_or_else(|| {
                SelectionError::UnknownValue {
                    option: option.name.clone(),
                }
            })?),
            None => option
                .sold_values()
                .find(|value| value.is_default)
                .or_else(|| option.sold_values().next()),
        };

    value.ok_or_else(|| SelectionError::MissingOption {
        option: option.name.clone(),
    })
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
