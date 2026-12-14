use std::collections::BTreeMap;

use app::billing::Credits;
use app::models::{
    Addon, AddonDisplay, AddonOffer, AddonResource, Category, OptionKind, Product, ProductOption, ProductOptionValue,
};
use app::store::{Offer, Selection, SelectionError};
use laravel::model::{create, joined};
use laravel::testing::prelude::*;

struct Fixture {
    product: Product,
    software: ProductOption,
    vanilla: ProductOptionValue,
    forge: ProductOptionValue,
    world: ProductOption,
    flat: ProductOptionValue,
    backups: Addon,
}

async fn fixture() -> laravel::Result<Fixture> {
    let product = create!(Product::factory() { price_per_month: Credits::from_credits(4), stock: 3 }).await?;
    let software = create!(ProductOption::factory() {
        product: &product,
        name: "Software",
        env_key: "TYPE",
        is_required: true,
    })
    .await?;
    let vanilla = create!(ProductOptionValue::factory() { product_option: &software, label: "Vanilla" }).await?;
    let forge = create!(ProductOptionValue::factory() {
        product_option: &software,
        label: "Forge",
        price_per_month: Credits::from_units(1_500),
        sort_order: 1,
    })
    .await?;
    let world = create!(ProductOption::factory() {
        product: &product,
        name: "World",
        env_key: "LEVEL",
        is_required: false,
        sort_order: 1,
    })
    .await?;
    let flat = create!(ProductOptionValue::factory() { product_option: &world, label: "Flat" }).await?;
    let backups = create!(Addon::factory() {
        name: "Backups",
        resource: AddonResource::Backups,
        amount: 1u32,
        price_per_month: Credits::from_credits(2),
        max_quantity: 2u32,
    })
    .await?;
    product.addons().attach(&backups).await?;

    Ok(Fixture {
        product,
        software,
        vanilla,
        forge,
        world,
        flat,
        backups,
    })
}

fn selection(options: &[(u64, u64)], addons: &[(u64, u32)]) -> Selection {
    Selection {
        options: options.iter().copied().collect::<BTreeMap<_, _>>(),
        addons: addons.iter().copied().collect::<BTreeMap<_, _>>(),
    }
}

#[laravel::test]
async fn an_empty_selection_takes_each_options_first_sold_value(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let offer = Offer::load(fixture.product).await?;

    let configured = offer.resolve(&Selection::default()).unwrap();

    assert_eq!(
        configured.selection(),
        selection(
            &[
                (fixture.software.id, fixture.vanilla.id),
                (fixture.world.id, fixture.flat.id)
            ],
            &[]
        )
    );
    assert_eq!(configured.quote().unwrap().monthly, Credits::from_credits(4));

    Ok(())
}

#[laravel::test]
async fn chosen_values_and_addons_are_priced(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let offer = Offer::load(fixture.product).await?;
    let chosen = selection(
        &[
            (fixture.software.id, fixture.forge.id),
            (fixture.world.id, fixture.flat.id),
        ],
        &[(fixture.backups.id, 2)],
    );

    let configured = offer.resolve(&chosen).unwrap();
    let quote = configured.quote().unwrap();

    assert_eq!(configured.selection(), chosen);
    assert_eq!(quote.monthly, Credits::from_units(4_000 + 1_500 + 4_000));
    assert_eq!(quote.limits.backup_limit, offer.product.limits.backup_limit + 2);
    assert_eq!(quote.configuration.options[0].label, "Forge");
    assert_eq!(quote.configuration.addons[0].quantity, 2);

    Ok(())
}

#[laravel::test]
async fn the_query_string_round_trips(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let chosen = selection(
        &[
            (fixture.software.id, fixture.forge.id),
            (fixture.world.id, fixture.flat.id),
        ],
        &[(fixture.backups.id, 1)],
    );
    let category = Category::find_or_fail(fixture.product.category_id).await?;

    assert_eq!(
        chosen.to_query(),
        format!(
            "options%5B{}%5D={}&options%5B{}%5D={}&addons%5B{}%5D=1",
            fixture.software.id, fixture.forge.id, fixture.world.id, fixture.flat.id, fixture.backups.id
        )
    );

    app.get(format!(
        "/store/{}/{}?{}",
        category.slug,
        fixture.product.slug,
        chosen.to_query()
    ))
    .await
    .assert_inertia()
    .equals("selection", json!(chosen));

    Ok(())
}

#[laravel::test]
async fn choices_must_belong_to_the_product(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let stranger = ProductOptionValue::factory().create().await?;
    let unattached = Addon::factory().create().await?;
    let inactive = create!(Addon::factory() { is_active: false }).await?;
    fixture.product.addons().attach(&inactive).await?;
    let offer = Offer::load(fixture.product).await?;

    let cases = [
        (
            selection(&[(stranger.product_option_id, stranger.id)], &[]),
            SelectionError::UnknownOption,
        ),
        (
            selection(&[(fixture.software.id, stranger.id)], &[]),
            SelectionError::UnknownValue {
                option: "Software".into(),
            },
        ),
        (
            selection(&[(fixture.world.id, fixture.forge.id)], &[]),
            SelectionError::UnknownValue { option: "World".into() },
        ),
        (selection(&[], &[(unattached.id, 1)]), SelectionError::UnknownAddon),
        (selection(&[], &[(inactive.id, 1)]), SelectionError::UnknownAddon),
        (
            selection(&[], &[(fixture.backups.id, 3)]),
            SelectionError::TooManyAddons {
                addon: "Backups".into(),
                max: 2,
            },
        ),
    ];

    for (chosen, error) in cases {
        assert_eq!(offer.resolve(&chosen).err(), Some(error));
    }

    assert!(offer.resolve(&selection(&[], &[(unattached.id, 0)])).is_ok());

    Ok(())
}

#[laravel::test]
async fn only_offered_options_and_sold_values_can_be_chosen(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let paper = create!(ProductOptionValue::factory() {
        product_option: &fixture.software,
        label: "Paper",
        is_default: true,
        is_offered: false,
    })
    .await?;
    let seed = create!(ProductOption::factory() { product: &fixture.product, name: "Seed", is_offered: false }).await?;
    let random = create!(ProductOptionValue::factory() { product_option: &seed }).await?;
    let offer = Offer::load(fixture.product).await?;

    assert_eq!(
        offer.resolve(&selection(&[(fixture.software.id, paper.id)], &[])).err(),
        Some(SelectionError::UnknownValue {
            option: "Software".into()
        })
    );
    assert_eq!(
        offer.resolve(&selection(&[(seed.id, random.id)], &[])).err(),
        Some(SelectionError::UnknownOption)
    );

    let configured = offer.resolve(&Selection::default()).unwrap();
    assert_eq!(
        configured.selection().options.get(&fixture.software.id),
        Some(&fixture.vanilla.id)
    );
    assert!(!configured.selection().options.contains_key(&seed.id));

    Ok(())
}

#[laravel::test]
async fn offered_options_need_a_sold_value(_app: Application) -> laravel::Result<()> {
    let product = Product::factory().create().await?;
    create!(ProductOption::factory() { product: &product, name: "Software", is_required: true }).await?;
    let offer = Offer::load(product).await?;

    assert_eq!(
        offer.resolve(&Selection::default()).err(),
        Some(SelectionError::MissingOption {
            option: "Software".into()
        })
    );

    Ok(())
}

#[laravel::test]
async fn only_listed_products_in_stock_can_be_ordered(_app: Application) -> laravel::Result<()> {
    let sold_out = create!(Product::factory() { stock: 0 }).await?;
    let hidden = Product::factory().hidden().create().await?;
    let category = Category::factory().hidden().create().await?;
    let in_hidden_category = create!(Product::factory() { category: &category }).await?;

    let sold_out = Offer::load(sold_out).await?;
    assert_eq!(
        sold_out.resolve(&Selection::default()).err(),
        Some(SelectionError::OutOfStock)
    );

    for product in [hidden, in_hidden_category] {
        let offer = Offer::load(product).await?;

        assert_eq!(
            offer.resolve(&Selection::default()).err(),
            Some(SelectionError::Unavailable)
        );
        assert!(offer.configure(&Selection::default()).is_ok());
    }

    Ok(())
}

#[laravel::test]
async fn a_toggle_is_off_unless_switched_on(_app: Application) -> laravel::Result<()> {
    let product = create!(Product::factory() { price_per_month: Credits::from_credits(4) }).await?;
    let mods = create!(ProductOption::factory() {
        product: &product,
        name: "Mods",
        kind: OptionKind::Toggle,
        is_required: false,
    })
    .await?;
    let off = create!(ProductOptionValue::factory() { product_option: &mods, value: "false" }).await?;
    let on = create!(ProductOptionValue::factory() {
        product_option: &mods,
        value: "true",
        price_per_month: Credits::from_units(500),
        sort_order: 1,
    })
    .await?;
    let offer = Offer::load(product).await?;

    let default = offer.resolve(&Selection::default()).unwrap();
    let switched_on = offer.resolve(&selection(&[(mods.id, on.id)], &[])).unwrap();

    assert_eq!(default.selection(), selection(&[(mods.id, off.id)], &[]));
    assert_eq!(default.quote().unwrap().monthly, Credits::from_credits(4));
    assert_eq!(switched_on.quote().unwrap().monthly, Credits::from_units(4_500));
    assert_eq!(
        switched_on
            .quote()
            .unwrap()
            .configuration
            .environment()
            .get(&mods.env_key)
            .map(String::as_str),
        Some("true")
    );

    Ok(())
}

#[laravel::test]
async fn addons_are_capped_by_the_products_terms(_app: Application) -> laravel::Result<()> {
    let product = Product::factory().create().await?;
    let ports = create!(Addon::factory() { name: "Ports", resource: AddonResource::Ports, max_quantity: 5u32 }).await?;
    let backups = create!(Addon::factory() { name: "Backups", max_quantity: 10u32 }).await?;
    product
        .addons()
        .attach((
            &ports,
            joined!(AddonOffer {
                display: AddonDisplay::Toggle
            }),
        ))
        .await?;
    product
        .addons()
        .attach((&backups, joined!(AddonOffer { max_quantity: 3u32 })))
        .await?;
    let offer = Offer::load(product).await?;

    assert!(
        offer
            .resolve(&selection(&[], &[(ports.id, 1), (backups.id, 3)]))
            .is_ok()
    );
    assert_eq!(
        offer.resolve(&selection(&[], &[(ports.id, 2)])).err(),
        Some(SelectionError::TooManyAddons {
            addon: "Ports".into(),
            max: 1,
        })
    );
    assert_eq!(
        offer.resolve(&selection(&[], &[(backups.id, 4)])).err(),
        Some(SelectionError::TooManyAddons {
            addon: "Backups".into(),
            max: 3,
        })
    );

    Ok(())
}
