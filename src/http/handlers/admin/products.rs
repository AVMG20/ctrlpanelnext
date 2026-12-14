use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{JoinValues, create, joined, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest, invalid};
use serde::Serialize;

use crate::billing::Credits;
use crate::models::{
    Addon, AddonDisplay, AddonOffer, AddonResource, AdminPolicy, Category, ChoiceTerms, GameTemplate, Limits,
    OptionKind, OptionTerms, Product, ProductOption, Server, VariableChoice,
};
use crate::store;

#[laravel::input(fills = Product)]
pub struct ProductForm {
    #[validate(required, exists(Category::id))]
    pub category_id: u64,
    #[validate(required, exists(GameTemplate::id))]
    pub game_template_id: u64,
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(
        required,
        max_length(255),
        regex(r"\A[a-z0-9]+(-[a-z0-9]+)*\z").message("The slug may only contain letters, numbers, and dashes."),
    )]
    pub slug: String,
    #[validate(max_length(500))]
    pub short_description: Option<String>,
    #[validate(max_length(32))]
    pub badge: Option<String>,
    #[serde(default)]
    pub is_visible: bool,
    #[serde(default)]
    pub is_featured: bool,
    #[validate(min_value(0), label = "stock")]
    pub stock: Option<i32>,
    #[serde(default)]
    #[validate(min_value(0), max_value(100_000))]
    pub sort_order: i32,
    #[fill(skip)]
    #[validate(required, min_value(64), max_value(1_048_576), label = "memory")]
    pub memory_mb: u32,
    #[fill(skip)]
    #[validate(required, min_value(1), max_value(25_600), label = "CPU")]
    pub cpu_percent: u32,
    #[fill(skip)]
    #[validate(required, min_value(64), max_value(10_485_760), label = "disk")]
    pub disk_mb: u32,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_value(1_048_576), label = "swap")]
    pub swap_mb: u32,
    #[fill(skip)]
    #[validate(required, min_value(1), max_value(100), label = "ports")]
    pub port_limit: u32,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_value(1000), label = "backups")]
    pub backup_limit: u32,
    #[fill(skip)]
    #[validate(max_value(1000), label = "databases")]
    pub database_limit: Option<u32>,
    #[fill(skip)]
    #[validate(
        required,
        decimal(0, 3),
        min_value(0),
        max_value(1_000_000_000),
        label = "monthly price"
    )]
    pub price_per_month: Decimal,
    #[fill(skip)]
    #[validate(required, decimal(0, 3), min_value(0), max_value(1_000_000_000), label = "setup fee")]
    pub setup_fee: Decimal,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(100))]
    pub addons: Vec<AddonTermsForm>,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(100))]
    pub options: Vec<OptionTermsForm>,
}

/// An addon the product offers, and how: a toggle, or a quantity up to the product's own cap.
#[laravel::input]
pub struct AddonTermsForm {
    #[validate(required, exists(Addon::id), label = "addon")]
    pub addon_id: u64,
    pub display: AddonDisplay,
    #[validate(min_value(1), max_value(1000), label = "maximum quantity")]
    pub max_quantity: Option<u32>,
    #[validate(decimal(0, 3), min_value(0), max_value(1_000_000_000), label = "monthly price")]
    pub price_per_month: Option<Decimal>,
}

/// How the product sells one of its template's order options. Its choices are complete: a choice
/// left out isn't sold. An option left out keeps its current terms.
#[laravel::input]
pub struct OptionTermsForm {
    #[validate(required, max_length(255), label = "option")]
    pub env_key: String,
    #[serde(default)]
    pub is_offered: bool,
    #[validate(max_length(255))]
    pub default: Option<String>,
    #[serde(default)]
    #[validate(max_items(500))]
    pub choices: Vec<ChoiceTermsForm>,
}

#[laravel::input]
pub struct ChoiceTermsForm {
    #[validate(required, max_length(255), label = "choice")]
    pub value: String,
    #[serde(default)]
    pub is_offered: bool,
    #[validate(decimal(0, 3), min_value(0), max_value(1_000_000_000), label = "surcharge")]
    pub price_per_month: Option<Decimal>,
}

impl ValidatesRequest for ProductForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.can(AdminPolicy::access, ()).await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let mut unique = Rule::unique(Product::slug);
        if request.route("product").is_some() {
            unique = unique.ignore(request.model::<Product>("product").await?.id);
        }

        Ok(rules.field("slug", [unique]))
    }
}

impl ProductForm {
    fn limits(&self) -> Limits {
        Limits {
            memory_mb: self.memory_mb,
            cpu_percent: self.cpu_percent,
            disk_mb: self.disk_mb,
            swap_mb: self.swap_mb,
            port_limit: self.port_limit,
            backup_limit: self.backup_limit,
            database_limit: self.database_limit,
        }
    }

    /// The `addon_product` rows to sync. A toggle sells at most one unit, so it keeps no maximum.
    fn addon_offers(&self) -> laravel::Result<Vec<(u64, JoinValues<AddonOffer>)>> {
        let mut offers = Vec::with_capacity(self.addons.len());

        for (index, terms) in self.addons.iter().enumerate() {
            if offers.iter().any(|(id, _)| *id == terms.addon_id) {
                invalid!(format!("addons.{index}.addon_id") => "This addon is already offered.");
            }

            let max_quantity = match terms.display {
                AddonDisplay::Toggle => None,
                AddonDisplay::Quantity => terms.max_quantity,
            };

            offers.push((
                terms.addon_id,
                joined!(AddonOffer {
                    display: terms.display,
                    max_quantity,
                    price_per_month: terms.price_per_month.as_ref().map(store::credits),
                }),
            ));
        }

        Ok(offers)
    }

    /// The option terms to sync, checked against the template's order options. A required option
    /// is always offered, and an offered option sells at least one choice, its default among them.
    fn option_terms(&self, template: &GameTemplate) -> laravel::Result<Vec<OptionTerms>> {
        let mut all: Vec<OptionTerms> = Vec::with_capacity(self.options.len());

        for (index, terms) in self.options.iter().enumerate() {
            let Some((variable, order_option)) = template
                .variables
                .iter()
                .find(|variable| variable.key == terms.env_key)
                .and_then(|variable| Some((variable, variable.order_option.as_ref()?)))
            else {
                invalid!(format!("options.{index}.env_key") => format!("{} has no {} order option.", template.name, terms.env_key));
            };
            if all.iter().any(|existing| existing.env_key == terms.env_key) {
                invalid!(format!("options.{index}.env_key") => "This option is listed twice.");
            }

            for (choice_index, choice) in terms.choices.iter().enumerate() {
                if !variable.choices.iter().any(|known| known.value == choice.value) {
                    invalid!(format!("options.{index}.choices.{choice_index}.value") => format!("{} isn't one of the template's choices.", choice.value));
                }
            }

            let is_offered = order_option.required || terms.is_offered;
            let is_sold = |value: &str| {
                terms
                    .choices
                    .iter()
                    .any(|choice| choice.value == value && choice.is_offered)
            };
            if is_offered && !terms.choices.iter().any(|choice| choice.is_offered) {
                invalid!(format!("options.{index}.choices") => "Sell at least one choice.");
            }
            if is_offered && terms.default.as_deref().is_some_and(|default| !is_sold(default)) {
                invalid!(format!("options.{index}.default") => "The default must be a choice you sell.");
            }

            all.push(OptionTerms {
                env_key: terms.env_key.clone(),
                is_offered: Some(is_offered),
                default: terms.default.clone(),
                choices: variable
                    .choices
                    .iter()
                    .map(|known| {
                        let choice = terms.choices.iter().find(|choice| choice.value == known.value);

                        ChoiceTerms {
                            value: known.value.clone(),
                            is_offered: Some(choice.is_some_and(|choice| choice.is_offered)),
                            price_per_month: Some(
                                choice
                                    .and_then(|choice| choice.price_per_month.as_ref())
                                    .map(store::credits)
                                    .unwrap_or_default(),
                            ),
                        }
                    })
                    .collect(),
            });
        }

        Ok(all)
    }
}

pub async fn index() -> laravel::Result<Page> {
    let products = Product::query()
        .with((Product::category, Product::game_template))
        .order_by(Product::category_id)
        .order_by(Product::sort_order)
        .order_by(Product::id)
        .get()
        .await?;

    Ok(inertia::render(
        "Admin/Products/Index",
        props! { products => products.iter().map(ProductRow::from).collect::<Vec<_>>() },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    head::merge(Head::new().title("New product"));

    Ok(inertia::render(
        "Admin/Products/Form",
        props! {
            product => None::<ProductDetails>,
            choices => Choices::load().await?,
        },
    ))
}

pub async fn store(Valid(form): Valid<ProductForm>) -> laravel::Result<Redirect> {
    let offers = form.addon_offers()?;
    let template = GameTemplate::find_or_fail(form.game_template_id).await?;
    let terms = form.option_terms(&template)?;

    let product = db::transaction(async |_| {
        let product = create!(Product {
            limits: form.limits(),
            price_per_month: store::credits(&form.price_per_month),
            setup_fee: store::credits(&form.setup_fee),
            ..&form
        })
        .await?;
        product.addons().sync(offers).await?;
        ProductOption::sync(&product, &template, &terms).await?;

        Ok(product)
    })
    .await?;

    inertia::flash("success", format!("{} was created.", product.name))?;

    Ok(redirect!(edit, &product))
}

pub async fn edit(product: Product) -> laravel::Result<Page> {
    head::merge(Head::new().title(format!("Edit {}", product.name)));

    Ok(inertia::render(
        "Admin/Products/Form",
        props! {
            draft => product.draft.clone(),
            draft_saved_at => product.draft_saved_at,
            product => ProductDetails::load(product).await?,
            choices => Choices::load().await?,
        },
    ))
}

pub async fn update(mut product: Product, Valid(form): Valid<ProductForm>) -> laravel::Result<Redirect> {
    let offers = form.addon_offers()?;
    let template = GameTemplate::find_or_fail(form.game_template_id).await?;
    let terms = form.option_terms(&template)?;

    db::transaction(async |_| {
        update!(product {
            limits: form.limits(),
            price_per_month: store::credits(&form.price_per_month),
            setup_fee: store::credits(&form.setup_fee),
            draft: None,
            draft_saved_at: None,
            ..&form
        })
        .await?;
        product.addons().sync(offers).await?;
        ProductOption::sync(&product, &template, &terms).await
    })
    .await?;

    inertia::flash("success", format!("{} was saved.", product.name))?;

    Ok(Redirect::back())
}

pub async fn destroy(product: Product) -> laravel::Result<Redirect> {
    if Server::query()
        .filter(Server::product_id.eq(product.id))
        .exists()
        .await?
    {
        inertia::flash(
            "error",
            "Servers were ordered from this product, so it can't be deleted. Hide it from the store instead.",
        )?;

        return Ok(Redirect::back());
    }

    let name = product.name.clone();
    product.delete().await?;

    inertia::flash("success", format!("{name} was deleted."))?;

    Ok(redirect!(index))
}

#[derive(Serialize)]
struct ProductRow {
    id: u64,
    name: String,
    slug: String,
    category: String,
    category_slug: String,
    game: String,
    memory_mb: u32,
    cpu_percent: u32,
    disk_mb: u32,
    price_per_month: Credits,
    price_per_month_formatted: String,
    is_visible: bool,
    is_featured: bool,
    stock: Option<i32>,
}

impl From<&Product> for ProductRow {
    fn from(product: &Product) -> Self {
        Self {
            id: product.id,
            name: product.name.clone(),
            slug: product.slug.clone(),
            category: product.category.name.clone(),
            category_slug: product.category.slug.clone(),
            game: product.game_template.name.clone(),
            memory_mb: product.limits.memory_mb,
            cpu_percent: product.limits.cpu_percent,
            disk_mb: product.limits.disk_mb,
            price_per_month: product.price_per_month,
            price_per_month_formatted: product.price_per_month.formatted(),
            is_visible: product.is_visible,
            is_featured: product.is_featured,
            stock: product.stock,
        }
    }
}

/// A product with everything its edit page manages: its fields, option terms, and addons.
#[derive(Serialize)]
struct ProductDetails {
    #[serde(flatten)]
    product: Product,
    price_per_month_formatted: String,
    setup_fee_formatted: String,
    addons: Vec<AddonTerms>,
    options: Vec<OptionTermsDetails>,
    servers_count: u64,
}

impl ProductDetails {
    async fn load(product: Product) -> laravel::Result<Self> {
        let addons = product
            .addons()
            .joined()
            .get()
            .await?
            .iter()
            .map(|addon| AddonTerms {
                addon_id: addon.id,
                display: addon.join.display,
                max_quantity: addon.join.max_quantity,
                price_per_month: addon.join.price_per_month.map(Credits::formatted),
            })
            .collect();
        let options = ProductOption::for_product(&product)
            .await?
            .iter()
            .map(OptionTermsDetails::from)
            .collect();
        let servers_count = Server::query()
            .filter(Server::product_id.eq(product.id))
            .count()
            .await?;

        Ok(Self {
            price_per_month_formatted: product.price_per_month.formatted(),
            setup_fee_formatted: product.setup_fee.formatted(),
            product,
            addons,
            options,
            servers_count,
        })
    }
}

/// The terms an offered addon has on the product, with prices as the form edits them.
#[derive(Serialize)]
struct AddonTerms {
    addon_id: u64,
    display: AddonDisplay,
    max_quantity: Option<u32>,
    price_per_month: Option<String>,
}

/// How the product sells one of its template's order options, with surcharges as the form edits
/// them.
#[derive(Serialize)]
struct OptionTermsDetails {
    env_key: String,
    is_offered: bool,
    default: Option<String>,
    choices: Vec<ChoiceTermsDetails>,
}

#[derive(Serialize)]
struct ChoiceTermsDetails {
    value: String,
    is_offered: bool,
    price_per_month: String,
}

impl From<&ProductOption> for OptionTermsDetails {
    fn from(option: &ProductOption) -> Self {
        Self {
            env_key: option.env_key.clone(),
            is_offered: option.is_offered,
            default: option
                .values
                .iter()
                .find(|value| value.is_default)
                .map(|value| value.value.clone()),
            choices: option
                .values
                .iter()
                .map(|value| ChoiceTermsDetails {
                    value: value.value.clone(),
                    is_offered: value.is_offered,
                    price_per_month: value.price_per_month.formatted(),
                })
                .collect(),
        }
    }
}

/// What the product form's selects offer.
#[derive(Serialize)]
struct Choices {
    categories: Vec<Choice>,
    game_templates: Vec<TemplateChoice>,
    addons: Vec<AddonChoice>,
}

#[derive(Serialize)]
struct Choice {
    id: u64,
    name: String,
}

#[derive(Serialize)]
struct TemplateChoice {
    id: u64,
    name: String,
    order_options: Vec<OrderOptionChoice>,
}

/// One of a template's order options, which every product on the template inherits.
#[derive(Serialize)]
struct OrderOptionChoice {
    key: String,
    label: String,
    hint: Option<String>,
    required: bool,
    display: OptionKind,
    default: String,
    choices: Vec<VariableChoice>,
}

#[derive(Serialize)]
struct AddonChoice {
    id: u64,
    name: String,
    resource: AddonResource,
    amount: u32,
    price_per_month_formatted: String,
    max_quantity: u32,
    default_display: AddonDisplay,
    is_active: bool,
}

impl Choices {
    async fn load() -> laravel::Result<Self> {
        let categories = Category::query()
            .order_by(Category::sort_order)
            .order_by(Category::id)
            .get()
            .await?
            .into_iter()
            .map(|category| Choice {
                id: category.id,
                name: category.name,
            })
            .collect();
        let game_templates = GameTemplate::query()
            .order_by(GameTemplate::name)
            .get()
            .await?
            .into_iter()
            .map(|template| TemplateChoice {
                id: template.id,
                order_options: template
                    .variables
                    .iter()
                    .filter_map(|variable| {
                        let option = variable.order_option.as_ref()?;

                        Some(OrderOptionChoice {
                            key: variable.key.clone(),
                            label: option.label.clone().unwrap_or_else(|| variable.label.clone()),
                            hint: option.hint.clone().or_else(|| variable.description.clone()),
                            required: option.required,
                            display: option.display,
                            default: variable.default.clone(),
                            choices: variable.choices.clone(),
                        })
                    })
                    .collect(),
                name: template.name,
            })
            .collect();
        let addons = Addon::query()
            .order_by(Addon::sort_order)
            .order_by(Addon::id)
            .get()
            .await?
            .into_iter()
            .map(|addon| AddonChoice {
                id: addon.id,
                price_per_month_formatted: addon.price_per_month.formatted(),
                max_quantity: addon.max_quantity,
                default_display: addon.default_display(),
                resource: addon.resource,
                amount: addon.amount,
                is_active: addon.is_active,
                name: addon.name,
            })
            .collect();

        Ok(Self {
            categories,
            game_templates,
            addons,
        })
    }
}
