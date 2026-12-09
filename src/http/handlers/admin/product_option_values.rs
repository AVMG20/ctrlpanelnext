use laravel::inertia;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{AdminPolicy, OptionKind, ProductOption, ProductOptionValue};
use crate::store;

#[laravel::input(fills = ProductOptionValue)]
#[validate(authorize(AdminPolicy::access), form = "value")]
pub struct ValueForm {
    #[validate(required, max_length(255))]
    pub label: String,
    #[validate(required, max_length(255))]
    pub value: String,
    #[fill(skip)]
    #[validate(
        required,
        decimal(0, 3),
        min_value(0),
        max_value(1_000_000_000),
        label = "monthly price"
    )]
    pub price_per_month: Decimal,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    #[validate(min_value(0), max_value(100_000))]
    pub sort_order: i32,
}

pub async fn store(product_option: ProductOption, Valid(form): Valid<ValueForm>) -> laravel::Result<Redirect> {
    check_unique(&product_option, None, &form.value).await?;
    check_room(&product_option).await?;

    let value = create!(ProductOptionValue {
        product_option: &product_option,
        price_per_month: store::credits(&form.price_per_month),
        ..&form
    })
    .await?;
    keep_single_default(&value).await?;

    inertia::flash(
        "success",
        format!("{} was added to {}.", value.label, product_option.name),
    )?;

    Ok(Redirect::back())
}

pub async fn update(
    mut product_option_value: ProductOptionValue,
    Valid(form): Valid<ValueForm>,
) -> laravel::Result<Redirect> {
    let option = ProductOption::find_or_fail(product_option_value.product_option_id).await?;
    check_unique(&option, Some(product_option_value.id), &form.value).await?;

    update!(product_option_value {
        price_per_month: store::credits(&form.price_per_month),
        ..&form
    })
    .await?;
    keep_single_default(&product_option_value).await?;

    inertia::flash("success", format!("{} was saved.", product_option_value.label))?;

    Ok(Redirect::back())
}

pub async fn destroy(product_option_value: ProductOptionValue) -> laravel::Result<Redirect> {
    let label = product_option_value.label.clone();
    product_option_value.delete().await?;

    inertia::flash("success", format!("{label} was deleted."))?;

    Ok(Redirect::back())
}

async fn check_unique(option: &ProductOption, value_id: Option<u64>, value: &str) -> laravel::Result<()> {
    let taken = option
        .values()
        .filter(ProductOptionValue::value.eq(value))
        .get()
        .await?
        .iter()
        .any(|existing| Some(existing.id) != value_id);

    if taken {
        invalid!(value => "Another choice of this option already has this value.");
    }

    Ok(())
}

/// A toggle has exactly two values: its first is "off" and its second "on".
async fn check_room(option: &ProductOption) -> laravel::Result<()> {
    if option.kind == OptionKind::Toggle && option.values().count().await? >= 2 {
        invalid!(value => "A toggle already has its off and on values. Edit one of them instead.");
    }

    Ok(())
}

/// An option has at most one default value, so marking one clears the others.
async fn keep_single_default(value: &ProductOptionValue) -> laravel::Result<()> {
    if value.is_default {
        update!(ProductOptionValue::query()
            .filter(ProductOptionValue::product_option_id.eq(value.product_option_id))
            .filter(ProductOptionValue::id.ne(value.id)) {
            is_default: false,
        })
        .await?;
    }

    Ok(())
}
