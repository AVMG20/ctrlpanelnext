use laravel::db::seeder;
use laravel::model::create;

use super::games::{ADDONS, GAMES};
use crate::billing::Credits;
use laravel::model::joined;

use crate::models::{
    Addon, AddonDisplay, AddonOffer, AddonResource, Category, ChoiceTerms, GameTemplate, Limits, OptionTerms, Product,
    ProductOption,
};
use crate::templates;

/// One game the demo store sells: its template, its category, and the tiers in it.
pub struct Game {
    /// The slug of one of the `templates/*.json` files.
    pub template: &'static str,
    pub category: CategorySeed,
    pub tiers: &'static [Tier],
    /// How the tiers differ from the template's order options; everything else is inherited.
    pub options: &'static [OptionSeed],
    /// The addons from [`ADDONS`] offered on every tier.
    pub addons: &'static [OfferSeed],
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

/// How the tiers sell one of the template's order options, and what its choices cost extra.
pub struct OptionSeed {
    pub env_key: &'static str,
    pub is_offered: bool,
    /// Added to the monthly price per choice value, in thousandths of a credit.
    pub surcharges: &'static [(&'static str, i64)],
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

    let mut game_templates = Vec::new();
    for file in templates::bundled()? {
        game_templates.push(templates::save(&file).await?);
    }

    for (position, game) in GAMES.iter().enumerate() {
        let template = game_templates
            .iter()
            .find(|template| template.slug == game.template)
            .ok_or_else(|| laravel::Error::msg(format!("templates/{}.json doesn't exist.", game.template)))?;
        let category = upsert_category(&game.category, position).await?;

        for (position, tier) in game.tiers.iter().enumerate() {
            let product = upsert_product(tier, &category, template, position).await?;
            ProductOption::sync(&product, template, &option_terms(game.options)).await?;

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

fn option_terms(seeds: &[OptionSeed]) -> Vec<OptionTerms> {
    seeds
        .iter()
        .map(|seed| OptionTerms {
            env_key: seed.env_key.into(),
            is_offered: Some(seed.is_offered),
            default: None,
            choices: seed
                .surcharges
                .iter()
                .map(|(value, price)| ChoiceTerms {
                    value: (*value).into(),
                    is_offered: None,
                    price_per_month: Some(Credits::from_units(*price)),
                })
                .collect(),
        })
        .collect()
}
