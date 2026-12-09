use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{AdminPolicy, GameTemplate, OptionKind, Product, ProductOption};

#[laravel::input(fills = ProductOption)]
#[validate(authorize(AdminPolicy::access), form = "option")]
pub struct OptionForm {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    pub kind: OptionKind,
    #[validate(required, max_length(255), label = "template variable")]
    pub env_key: String,
    #[serde(default)]
    pub is_required: bool,
    #[serde(default)]
    #[validate(min_value(0), max_value(100_000))]
    pub sort_order: i32,
}

pub async fn store(product: Product, Valid(form): Valid<OptionForm>) -> laravel::Result<Redirect> {
    check_variable(&product, None, &form.env_key).await?;

    let option = create!(ProductOption {
        product: &product,
        ..form
    })
    .await?;

    inertia::flash("success", format!("The {} option was added.", option.name))?;

    Ok(Redirect::back())
}

pub async fn update(mut product_option: ProductOption, Valid(form): Valid<OptionForm>) -> laravel::Result<Redirect> {
    let product = Product::find_or_fail(product_option.product_id).await?;
    check_variable(&product, Some(product_option.id), &form.env_key).await?;
    check_toggle(&product_option, form.kind).await?;

    update!(product_option { ..form }).await?;

    inertia::flash("success", format!("The {} option was saved.", product_option.name))?;

    Ok(Redirect::back())
}

pub async fn destroy(product_option: ProductOption) -> laravel::Result<Redirect> {
    let name = product_option.name.clone();
    product_option.delete().await?;

    inertia::flash("success", format!("The {name} option was deleted."))?;

    Ok(Redirect::back())
}

/// A toggle switches between an "off" and an "on" value, so an option with more can't become one.
async fn check_toggle(option: &ProductOption, kind: OptionKind) -> laravel::Result<()> {
    if kind != OptionKind::Toggle {
        return Ok(());
    }

    let values = option.values().count().await?;
    if values > 2 {
        invalid!(kind => format!("A toggle has two values, off and on, but this option has {values}."));
    }

    Ok(())
}

/// An option must set one of the game template's variables, and only one option per product may
/// set each variable.
async fn check_variable(product: &Product, option_id: Option<u64>, env_key: &str) -> laravel::Result<()> {
    let template = GameTemplate::find_or_fail(product.game_template_id).await?;

    if !template.variables.iter().any(|variable| variable.key == env_key) {
        invalid!(env_key => format!("{} has no {env_key} variable.", template.name));
    }

    let taken = product
        .options()
        .filter(ProductOption::env_key.eq(env_key))
        .get()
        .await?
        .iter()
        .any(|option| Some(option.id) != option_id);

    if taken {
        invalid!(env_key => "Another option already sets this variable.");
    }

    Ok(())
}
