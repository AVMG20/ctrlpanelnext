use std::collections::BTreeMap;

use app::billing::Credits;
use app::models::{Addon, AddonResource, Category, Product, ProductOption, ProductOptionValue};
use app::store::{Offer, Selection, SelectionError};
use laravel::model::create;
use laravel::testing::prelude::*;

struct Fixture {
    product: Product,
    software: ProductOption,
    vanilla: ProductOptionValue,
    forge: ProductOptionValue,
    world: ProductOption,
    memory: Addon,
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
    create!(ProductOptionValue::factory() { product_option: &world, label: "Flat" }).await?;
    let memory = create!(Addon::factory() {
        name: "Memory",
        resource: AddonResource::MemoryMb,
        amount: 1024u32,
        price_per_month: Credits::from_credits(2),
        max_quantity: 2u32,
    })
    .await?;
    product.addons().attach(&memory).await?;

    Ok(Fixture {
        product,
        software,
        vanilla,
        forge,
        world,
        memory,
    })
}

fn selection(options: &[(u64, u64)], addons: &[(u64, u32)]) -> Selection {
    Selection {
        options: options.iter().copied().collect::<BTreeMap<_, _>>(),
        addons: addons.iter().copied().collect::<BTreeMap<_, _>>(),
    }
}

#[laravel::test]
async fn an_empty_selection_takes_each_required_options_first_value(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let offer = Offer::load(fixture.product).await?;

    let configured = offer.resolve(&Selection::default()).unwrap();

    assert_eq!(
        configured.selection(),
        selection(&[(fixture.software.id, fixture.vanilla.id)], &[])
    );
    assert_eq!(configured.quote().unwrap().monthly, Credits::from_credits(4));

    Ok(())
}

#[laravel::test]
async fn chosen_values_and_addons_are_priced(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let offer = Offer::load(fixture.product).await?;
    let chosen = selection(&[(fixture.software.id, fixture.forge.id)], &[(fixture.memory.id, 2)]);

    let configured = offer.resolve(&chosen).unwrap();
    let quote = configured.quote().unwrap();

    assert_eq!(configured.selection(), chosen);
    assert_eq!(quote.monthly, Credits::from_units(4_000 + 1_500 + 4_000));
    assert_eq!(quote.limits.memory_mb, offer.product.limits.memory_mb + 2048);
    assert_eq!(quote.configuration.options[0].label, "Forge");
    assert_eq!(quote.configuration.addons[0].quantity, 2);

    Ok(())
}

#[laravel::test]
async fn the_query_string_round_trips(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let chosen = selection(&[(fixture.software.id, fixture.forge.id)], &[(fixture.memory.id, 1)]);
    let category = Category::find_or_fail(fixture.product.category_id).await?;

    assert_eq!(
        chosen.to_query(),
        format!(
            "options%5B{}%5D={}&addons%5B{}%5D=1",
            fixture.software.id, fixture.forge.id, fixture.memory.id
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
            selection(&[], &[(fixture.memory.id, 3)]),
            SelectionError::TooManyAddons {
                addon: "Memory".into(),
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
async fn required_options_need_a_value(_app: Application) -> laravel::Result<()> {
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
