use laravel::db::{self, Transaction};
use serde::Deserialize;

/// Product options now come from their template's order options, and a product only decides which
/// it offers, which choices it sells, and their surcharges. Existing options keep what they sold
/// and charged; options for variables that aren't order options (difficulty, say) are dropped, and
/// order options a product didn't have yet are added, offered only when the template requires them.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for table in ["product_options", "product_option_values"] {
        tx.schema()
            .alter(table, |table| {
                table.boolean("is_offered").default(true);
            })
            .await?;
    }

    let products = db::query!(
        tx,
        "SELECT products.id, game_templates.variables FROM products \
         JOIN game_templates ON game_templates.id = products.game_template_id"
    )
    .select_as::<ProductRow>()
    .await?;

    for product in products {
        let order_options: Vec<&Variable> = product
            .variables
            .iter()
            .filter(|variable| variable.order_option.is_some())
            .collect();

        let options = db::query!(
            tx,
            "SELECT id, env_key FROM product_options WHERE product_id = {product.id}"
        )
        .select_as::<OptionRow>()
        .await?;
        for option in &options {
            if !order_options.iter().any(|variable| variable.key == option.env_key) {
                db::query!(
                    tx,
                    "DELETE FROM product_option_values WHERE product_option_id = {option.id}"
                )
                .delete()
                .await?;
                db::query!(tx, "DELETE FROM product_options WHERE id = {option.id}")
                    .delete()
                    .await?;
            }
        }

        for (position, variable) in order_options.into_iter().enumerate() {
            let existing = options.iter().find(|option| option.env_key == variable.key);
            convert_option(tx, product.id, variable, existing.map(|option| option.id), position).await?;
        }
    }

    Ok(())
}

/// Writes one order option for a product, keeping the choices an existing option sold.
async fn convert_option(
    tx: &mut Transaction<'_>,
    product_id: i64,
    variable: &Variable,
    existing: Option<i64>,
    position: usize,
) -> laravel::Result<()> {
    let order_option = variable.order_option.as_ref().expect("an order option");
    let name = order_option.label.clone().unwrap_or_else(|| variable.label.clone());
    let description = order_option.hint.clone().or_else(|| variable.description.clone());
    let kind = order_option.display.as_str();
    let required = order_option.required;
    let sort_order = position as i32;
    let offered = true;
    let now = laravel::now();

    let option_id = match existing {
        Some(id) => {
            db::query!(
                tx,
                "UPDATE product_options SET name = {name}, description = {description}, kind = {kind}, \
                 is_required = {required}, is_offered = {offered}, sort_order = {sort_order}, updated_at = {now} \
                 WHERE id = {id}"
            )
            .update()
            .await?;
            id
        }
        None => db::query!(
            tx,
            "INSERT INTO product_options \
             (product_id, name, description, kind, env_key, is_required, is_offered, sort_order, created_at, updated_at) \
             VALUES ({product_id}, {name}, {description}, {kind}, {variable.key}, {required}, {required}, \
             {sort_order}, {now}, {now}) RETURNING id"
        )
        .insert_returning_id()
        .await?
        .expect("an inserted option"),
    };

    let values = db::query!(
        tx,
        "SELECT id, value, is_default FROM product_option_values WHERE product_option_id = {option_id}"
    )
    .select_as::<ValueRow>()
    .await?;
    for value in &values {
        if !variable.choices.iter().any(|choice| choice.value == value.value) {
            db::query!(tx, "DELETE FROM product_option_values WHERE id = {value.id}")
                .delete()
                .await?;
        }
    }

    let kept: Vec<&ValueRow> = values
        .iter()
        .filter(|value| variable.choices.iter().any(|choice| choice.value == value.value))
        .collect();
    let sell_missing = kept.is_empty();
    let is_sold = |value: &str| sell_missing || kept.iter().any(|kept| kept.value == value);
    let default = kept
        .iter()
        .find(|value| value.is_default)
        .map(|value| value.value.clone())
        .or_else(|| is_sold(&variable.default).then(|| variable.default.clone()))
        .or_else(|| {
            variable
                .choices
                .iter()
                .find(|choice| is_sold(&choice.value))
                .map(|choice| choice.value.clone())
        });
    let no_surcharge = 0_i64;

    for (position, choice) in variable.choices.iter().enumerate() {
        let sort_order = position as i32;
        let is_default = default.as_deref() == Some(choice.value.as_str());

        match kept.iter().find(|value| value.value == choice.value) {
            Some(value) => {
                db::query!(
                    tx,
                    "UPDATE product_option_values SET label = {choice.label}, sort_order = {sort_order}, \
                     is_default = {is_default}, updated_at = {now} WHERE id = {value.id}"
                )
                .update()
                .await?;
            }
            None => {
                db::query!(
                    tx,
                    "INSERT INTO product_option_values \
                     (product_option_id, label, value, price_per_month, is_default, is_offered, sort_order, created_at, updated_at) \
                     VALUES ({option_id}, {choice.label}, {choice.value}, {no_surcharge}, {is_default}, {sell_missing}, \
                     {sort_order}, {now}, {now})"
                )
                .insert()
                .await?;
            }
        }
    }

    Ok(())
}

#[derive(db::FromRow)]
struct ProductRow {
    id: i64,
    #[db(json)]
    variables: Vec<Variable>,
}

#[derive(db::FromRow)]
struct OptionRow {
    id: i64,
    env_key: String,
}

#[derive(db::FromRow)]
struct ValueRow {
    id: i64,
    value: String,
    is_default: bool,
}

/// A template variable as `game_templates.variables` stored it when this migration was written.
#[derive(Deserialize)]
struct Variable {
    key: String,
    label: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    default: String,
    #[serde(default)]
    choices: Vec<Choice>,
    #[serde(default)]
    order_option: Option<OrderOption>,
}

#[derive(Deserialize)]
struct Choice {
    value: String,
    label: String,
}

#[derive(Deserialize)]
struct OrderOption {
    required: bool,
    #[serde(default)]
    display: Display,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    hint: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Display {
    #[default]
    Select,
    Radio,
    Toggle,
}

impl Display {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Select => "select",
            Self::Radio => "radio",
            Self::Toggle => "toggle",
        }
    }
}
