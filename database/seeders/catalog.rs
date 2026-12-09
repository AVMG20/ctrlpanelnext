use laravel::db::{Json, seeder};
use laravel::model::create;

use super::games::{ADDONS, GAMES};
use crate::billing::Credits;
use laravel::model::joined;

use crate::models::{
    Addon, AddonDisplay, AddonOffer, AddonResource, Category, DockerImage, GameTemplate, Limits, OptionKind,
    PortProtocol, Product, ProductOption, ProductOptionValue, TemplateVariable,
};

/// One game the demo store sells: its template, its category, and the tiers in it.
pub struct Game {
    pub template: Template,
    pub category: CategorySeed,
    pub tiers: &'static [Tier],
    pub options: &'static [OptionSeed],
    /// The addons from [`ADDONS`] offered on every tier.
    pub addons: &'static [OfferSeed],
}

pub struct Template {
    pub name: &'static str,
    pub slug: &'static str,
    pub description: &'static str,
    pub image: &'static str,
    pub images: &'static [(&'static str, &'static str)],
    pub stop_command: &'static str,
    pub ready_pattern: Option<&'static str>,
    pub port_env: Option<&'static str>,
    pub container_port: u16,
    pub protocol: PortProtocol,
    pub data_path: &'static str,
    pub notes: Option<&'static str>,
    pub variables: &'static [Variable],
}

pub struct Variable {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub default: &'static str,
    pub editable: bool,
    pub rules: Option<&'static str>,
}

/// A game's category. Its art is bundled as `public/images/games/<slug>.webp` (a 16:9 banner) and
/// `<slug>-icon.webp`.
pub struct CategorySeed {
    pub name: &'static str,
    pub slug: &'static str,
    pub description: &'static str,
    pub content_before: &'static str,
    pub content_after: &'static str,
}

pub struct Tier {
    pub name: &'static str,
    pub slug: &'static str,
    pub summary: &'static str,
    pub badge: Option<&'static str>,
    pub memory_mb: u32,
    pub cpu_percent: u32,
    pub disk_mb: u32,
    pub ports: u32,
    pub backups: u32,
    /// The monthly price in thousandths of a credit.
    pub price: i64,
    pub featured: bool,
}

pub struct OptionSeed {
    pub name: &'static str,
    pub description: &'static str,
    pub env_key: &'static str,
    pub kind: OptionKind,
    pub values: &'static [ValueSeed],
}

pub struct ValueSeed {
    pub label: &'static str,
    pub value: &'static str,
    /// Added to the monthly price, in thousandths of a credit.
    pub price: i64,
    pub is_default: bool,
}

/// How a game's tiers offer one of the [`ADDONS`].
pub struct OfferSeed {
    pub slug: &'static str,
    pub display: AddonDisplay,
    /// The tiers' own cap, or `None` for the addon's.
    pub max_quantity: Option<u32>,
}

pub struct AddonSeed {
    pub slug: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub resource: AddonResource,
    pub amount: u32,
    pub price: i64,
    pub max_quantity: u32,
}

#[seeder]
pub async fn catalog() -> laravel::Result<()> {
    let mut addons = Vec::with_capacity(ADDONS.len());
    for seed in ADDONS {
        addons.push(upsert_addon(seed).await?);
    }

    for (position, game) in GAMES.iter().enumerate() {
        let template = upsert_template(&game.template).await?;
        let category = upsert_category(&game.category, position).await?;

        for (position, tier) in game.tiers.iter().enumerate() {
            let product = upsert_product(tier, &category, &template, position).await?;

            for (position, option) in game.options.iter().enumerate() {
                upsert_option(option, &product, position).await?;
            }
            prune_options(game.options, &product).await?;

            product.addons().sync(offers(game.addons, &addons)).await?;
        }
    }

    Ok(())
}

async fn upsert_addon(seed: &AddonSeed) -> laravel::Result<Addon> {
    Addon::update_or_create(
        Addon::slug.eq(seed.slug),
        create!(Addon {
            name: seed.name,
            description: seed.description,
            resource: seed.resource,
            amount: seed.amount,
            price_per_month: Credits::from_units(seed.price),
            max_quantity: seed.max_quantity,
            ..
        }),
    )
    .await
}

fn offers(seeds: &[OfferSeed], addons: &[Addon]) -> Vec<(u64, laravel::model::JoinValues<AddonOffer>)> {
    seeds
        .iter()
        .filter_map(|seed| {
            let addon = addons.iter().find(|addon| addon.slug == seed.slug)?;

            Some((
                addon.id,
                joined!(AddonOffer {
                    display: seed.display,
                    max_quantity: seed.max_quantity,
                    price_per_month: None,
                }),
            ))
        })
        .collect()
}

async fn upsert_template(seed: &Template) -> laravel::Result<GameTemplate> {
    let docker_images = Json(
        seed.images
            .iter()
            .map(|(label, image)| DockerImage {
                label: (*label).into(),
                image: (*image).into(),
            })
            .collect::<Vec<_>>(),
    );
    let variables = Json(
        seed.variables
            .iter()
            .map(|variable| TemplateVariable {
                key: variable.key.into(),
                label: variable.label.into(),
                description: Some(variable.description.into()),
                default: variable.default.into(),
                user_editable: variable.editable,
                rules: variable.rules.map(Into::into),
            })
            .collect::<Vec<_>>(),
    );

    GameTemplate::update_or_create(
        GameTemplate::slug.eq(seed.slug),
        create!(GameTemplate {
            name: seed.name,
            description: seed.description,
            docker_image: seed.image,
            docker_images,
            stop_command: seed.stop_command,
            ready_pattern: seed.ready_pattern,
            variables,
            port_env: seed.port_env,
            container_port: seed.container_port,
            protocol: seed.protocol,
            data_path: seed.data_path,
            notes: seed.notes,
            ..
        }),
    )
    .await
}

async fn upsert_category(seed: &CategorySeed, position: usize) -> laravel::Result<Category> {
    Category::update_or_create(
        Category::slug.eq(seed.slug),
        create!(Category {
            name: seed.name,
            description: seed.description,
            icon: format!("/images/games/{}-icon.webp", seed.slug),
            image_path: format!("/images/games/{}.webp", seed.slug),
            sort_order: position as i32,
            content_before: seed.content_before,
            content_after: seed.content_after,
            ..
        }),
    )
    .await
}

async fn upsert_product(
    tier: &Tier,
    category: &Category,
    template: &GameTemplate,
    position: usize,
) -> laravel::Result<Product> {
    let limits = Limits {
        memory_mb: tier.memory_mb,
        cpu_percent: tier.cpu_percent,
        disk_mb: tier.disk_mb,
        swap_mb: 0,
        port_limit: tier.ports,
        backup_limit: tier.backups,
        database_limit: None,
    };

    Product::update_or_create(
        Product::slug.eq(tier.slug),
        create!(Product {
            category,
            game_template: template,
            name: tier.name,
            short_description: tier.summary,
            badge: tier.badge,
            limits,
            price_per_month: Credits::from_units(tier.price),
            is_featured: tier.featured,
            sort_order: position as i32,
            ..
        }),
    )
    .await
}

async fn upsert_option(seed: &OptionSeed, product: &Product, position: usize) -> laravel::Result<()> {
    let option = ProductOption::update_or_create(
        ProductOption::product_id.eq(product.id) & ProductOption::env_key.eq(seed.env_key),
        create!(ProductOption {
            name: seed.name,
            description: seed.description,
            kind: seed.kind,
            sort_order: position as i32,
            ..
        }),
    )
    .await?;

    for (position, value) in seed.values.iter().enumerate() {
        ProductOptionValue::update_or_create(
            ProductOptionValue::product_option_id.eq(option.id) & ProductOptionValue::value.eq(value.value),
            create!(ProductOptionValue {
                label: value.label,
                price_per_month: Credits::from_units(value.price),
                is_default: value.is_default,
                sort_order: position as i32,
                ..
            }),
        )
        .await?;
    }

    let values: Vec<&str> = seed.values.iter().map(|value| value.value).collect();
    ProductOptionValue::query()
        .filter(ProductOptionValue::product_option_id.eq(option.id) & ProductOptionValue::value.is_not_in(values))
        .delete()
        .await?;

    Ok(())
}

/// Removes options an earlier version of the demo catalog seeded, such as difficulty, which
/// players change in-game rather than at purchase.
async fn prune_options(seeds: &[OptionSeed], product: &Product) -> laravel::Result<()> {
    let keys: Vec<&str> = seeds.iter().map(|seed| seed.env_key).collect();

    ProductOption::query()
        .filter(ProductOption::product_id.eq(product.id) & ProductOption::env_key.is_not_in(keys))
        .delete()
        .await?;

    Ok(())
}
