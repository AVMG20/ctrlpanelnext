use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::billing::Credits;
use crate::models::{GameTemplate, OrderOption, Product, TemplateVariable};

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

/// One of the game template's order options, such as Minecraft's server software, as a product
/// sells it. Rows mirror the template (see [`ProductOption::sync`]): the name, description, kind,
/// required flag, order, and choices come from it, and the product only decides whether it offers
/// the option, which choices it sells, their surcharges, and the default.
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
    /// The template requires every product to offer it.
    #[default]
    pub is_required: bool,
    /// Customers choose it when ordering; otherwise servers get the template's default.
    #[default]
    pub is_offered: bool,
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
    /// The product sells this choice.
    #[default]
    pub is_offered: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub product_option: BelongsTo<ProductOption>,
}

/// What a product changes about one of its template's order options. Anything left out keeps the
/// product's current setting, or the default for an option or choice the product doesn't have yet:
/// an option is offered when the template requires it, and a choice is sold without a surcharge.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OptionTerms {
    pub env_key: String,
    pub is_offered: Option<bool>,
    /// The choice customers start with, when it differs from the template's default.
    pub default: Option<String>,
    pub choices: Vec<ChoiceTerms>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChoiceTerms {
    pub value: String,
    pub is_offered: Option<bool>,
    pub price_per_month: Option<Credits>,
}

impl ProductOption {
    /// A product's options in display order, with their values in display order.
    pub async fn for_product(product: &Product) -> laravel::Result<Vec<Self>> {
        product
            .options()
            .with(ProductOption::values.query(|values| {
                values
                    .order_by(ProductOptionValue::sort_order)
                    .order_by(ProductOptionValue::id)
            }))
            .order_by(ProductOption::sort_order)
            .order_by(ProductOption::id)
            .get()
            .await
    }

    /// The values customers may choose, in display order.
    pub fn sold_values(&self) -> impl Iterator<Item = &ProductOptionValue> {
        self.values.iter().filter(|value| value.is_offered)
    }

    /// Brings a product's options in line with its template's order options, applying `terms`.
    /// Options and choices the template no longer has are removed, new ones are added, and every
    /// option keeps at least one sold choice and exactly one default among them.
    pub async fn sync(product: &Product, template: &GameTemplate, terms: &[OptionTerms]) -> laravel::Result<()> {
        let current = Self::for_product(product).await?;
        let order_options: Vec<(&TemplateVariable, &OrderOption)> = template
            .variables
            .iter()
            .filter_map(|variable| Some((variable, variable.order_option.as_ref()?)))
            .collect();

        let keys: Vec<&str> = order_options
            .iter()
            .map(|(variable, _)| variable.key.as_str())
            .collect();
        ProductOption::query()
            .filter(ProductOption::product_id.eq(product.id) & ProductOption::env_key.is_not_in(keys))
            .delete()
            .await?;

        for (position, (variable, order_option)) in order_options.into_iter().enumerate() {
            let existing = current.iter().find(|option| option.env_key == variable.key);
            let terms = terms.iter().find(|terms| terms.env_key == variable.key);
            let is_offered = order_option.required
                || terms
                    .and_then(|terms| terms.is_offered)
                    .or(existing.map(|option| option.is_offered))
                    .unwrap_or(false);

            let option = ProductOption::update_or_create(
                ProductOption::product_id.eq(product.id) & ProductOption::env_key.eq(&variable.key),
                create!(ProductOption {
                    name: order_option.label.as_deref().unwrap_or(&variable.label),
                    description: order_option.hint.as_deref().or(variable.description.as_deref()),
                    kind: order_option.display,
                    is_required: order_option.required,
                    is_offered,
                    sort_order: position as i32,
                    ..
                }),
            )
            .await?;

            option.sync_values(variable, existing, terms).await?;
        }

        Ok(())
    }

    async fn sync_values(
        &self,
        variable: &TemplateVariable,
        existing: Option<&ProductOption>,
        terms: Option<&OptionTerms>,
    ) -> laravel::Result<()> {
        let mut choices: Vec<ChoiceRow<'_>> = variable
            .choices
            .iter()
            .map(|choice| {
                let current =
                    existing.and_then(|option| option.values.iter().find(|value| value.value == choice.value));
                let terms = terms.and_then(|terms| terms.choices.iter().find(|terms| terms.value == choice.value));

                ChoiceRow {
                    value: &choice.value,
                    label: &choice.label,
                    is_offered: terms
                        .and_then(|terms| terms.is_offered)
                        .or(current.map(|value| value.is_offered))
                        .unwrap_or(true),
                    price_per_month: terms
                        .and_then(|terms| terms.price_per_month)
                        .or(current.map(|value| value.price_per_month))
                        .unwrap_or_default(),
                }
            })
            .collect();

        if !choices.iter().any(|choice| choice.is_offered) {
            for choice in &mut choices {
                choice.is_offered = choice.value == variable.default;
            }
        }

        let is_sold = |value: &str| choices.iter().any(|choice| choice.value == value && choice.is_offered);
        let default = terms
            .and_then(|terms| terms.default.as_deref())
            .or_else(|| {
                existing
                    .and_then(|option| option.values.iter().find(|value| value.is_default))
                    .map(|value| value.value.as_str())
            })
            .filter(|value| is_sold(value))
            .or_else(|| is_sold(&variable.default).then_some(variable.default.as_str()))
            .or_else(|| {
                choices
                    .iter()
                    .find(|choice| choice.is_offered)
                    .map(|choice| choice.value)
            })
            .map(str::to_owned);

        for (position, choice) in choices.iter().enumerate() {
            ProductOptionValue::update_or_create(
                ProductOptionValue::product_option_id.eq(self.id) & ProductOptionValue::value.eq(choice.value),
                create!(ProductOptionValue {
                    label: choice.label,
                    price_per_month: choice.price_per_month,
                    is_default: default.as_deref() == Some(choice.value),
                    is_offered: choice.is_offered,
                    sort_order: position as i32,
                    ..
                }),
            )
            .await?;
        }

        let values: Vec<&str> = choices.iter().map(|choice| choice.value).collect();
        ProductOptionValue::query()
            .filter(ProductOptionValue::product_option_id.eq(self.id) & ProductOptionValue::value.is_not_in(values))
            .delete()
            .await?;

        Ok(())
    }
}

/// A template choice as the product will sell it.
struct ChoiceRow<'a> {
    value: &'a str,
    label: &'a str,
    is_offered: bool,
    price_per_month: Credits,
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
