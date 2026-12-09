use app::billing::Credits;
use app::models::{Addon, AddonResource, Category, Product, ProductOption, ProductOptionValue, Setting, User};
use app::settings::StoreContent;
use laravel::model::create;
use laravel::testing::prelude::*;

struct Catalog {
    category: Category,
    product: Product,
    software: ProductOption,
    vanilla: ProductOptionValue,
    forge: ProductOptionValue,
    memory: Addon,
}

async fn catalog() -> laravel::Result<Catalog> {
    let category = create!(Category::factory() { slug: "minecraft" }).await?;
    let product = create!(Product::factory() {
        category: &category,
        slug: "stone",
        price_per_month: Credits::from_credits(4),
        setup_fee: Credits::from_credits(1),
    })
    .await?;
    let software = create!(ProductOption::factory() { product: &product, name: "Software", env_key: "TYPE" }).await?;
    let vanilla = create!(ProductOptionValue::factory() {
        product_option: &software,
        label: "Vanilla",
        value: "VANILLA",
        is_default: true,
    })
    .await?;
    let forge = create!(ProductOptionValue::factory() {
        product_option: &software,
        label: "Forge",
        value: "FORGE",
        price_per_month: Credits::from_units(1_500),
        sort_order: 1,
    })
    .await?;
    let memory = create!(Addon::factory() {
        name: "Extra memory",
        resource: AddonResource::MemoryMb,
        amount: 1024u32,
        price_per_month: Credits::from_credits(2),
        max_quantity: 4u32,
    })
    .await?;
    product.addons().attach(&memory).await?;

    Ok(Catalog {
        category,
        product,
        software,
        vanilla,
        forge,
        memory,
    })
}

fn product_url(catalog: &Catalog) -> String {
    format!("/store/{}/{}", catalog.category.slug, catalog.product.slug)
}

#[laravel::test]
async fn the_configurator_quotes_the_defaults(app: Application) -> laravel::Result<()> {
    let catalog = catalog().await?;

    app.get(product_url(&catalog))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Store/Product")
        .equals(
            &format!("selection.options.{}", catalog.software.id),
            catalog.vanilla.id,
        )
        .equals("selection.addons", json!({}))
        .equals("selection_error", json!(null))
        .equals("quote.monthly", 4_000)
        .equals("quote.monthly_formatted", "4.000")
        .equals("quote.hourly_formatted", "0.005")
        .equals("quote.setup_fee_formatted", "1.000")
        .equals("quote.limits.memory_mb", 2048)
        .equals("is_preview", false);

    Ok(())
}

#[laravel::test]
async fn the_quote_follows_the_selection_in_the_query_string(app: Application) -> laravel::Result<()> {
    let catalog = catalog().await?;

    app.get(format!(
        "{}?options[{}]={}&addons[{}]=2",
        product_url(&catalog),
        catalog.software.id,
        catalog.forge.id,
        catalog.memory.id
    ))
    .await
    .assert_ok()
    .assert_inertia()
    .equals(&format!("selection.options.{}", catalog.software.id), catalog.forge.id)
    .equals(&format!("selection.addons.{}", catalog.memory.id), 2)
    .equals("quote.monthly", 4_000 + 1_500 + 2 * 2_000)
    .equals("quote.limits.memory_mb", 2048 + 2 * 1024)
    .has_count("quote.lines", 3)
    .equals("quote.lines.1.detail", "Forge")
    .equals("quote.lines.2.monthly_formatted", "4.000");

    Ok(())
}

#[laravel::test]
async fn an_invalid_selection_falls_back_to_the_defaults(app: Application) -> laravel::Result<()> {
    let catalog = catalog().await?;

    app.get(format!("{}?addons[{}]=9", product_url(&catalog), catalog.memory.id))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("selection_error", "At most 4 of the Extra memory addon may be added.")
        .equals("quote.monthly", 4_000);

    Ok(())
}

#[laravel::test]
async fn product_cards_show_hourly_prices_and_stock(app: Application) -> laravel::Result<()> {
    let catalog = catalog().await?;
    create!(Product::factory() { category: &catalog.category, stock: 0, sort_order: 1 }).await?;

    app.get(format!("/store/{}", catalog.category.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("products", 2)
        .equals("products.0.price_per_hour_formatted", "0.005")
        .equals("products.0.in_stock", true)
        .equals("products.1.in_stock", false);

    Ok(())
}

#[laravel::test]
async fn the_category_grid_shows_the_lowest_price(app: Application) -> laravel::Result<()> {
    let catalog = catalog().await?;
    create!(Product::factory() { category: &catalog.category, price_per_month: Credits::from_units(2_500) }).await?;
    create!(Product::factory() {
        category: &catalog.category,
        price_per_month: Credits::from_units(1_000),
        is_visible: false,
    })
    .await?;

    app.get("/")
        .await
        .assert_inertia()
        .equals("categories.0.products_count", 2)
        .equals("categories.0.price_from", 2_500)
        .equals("categories.0.price_from_formatted", "2.500");

    Ok(())
}

#[laravel::test]
async fn store_content_is_shown_on_storefront_pages(app: Application) -> laravel::Result<()> {
    let catalog = catalog().await?;
    Setting::put(&StoreContent {
        header_html: Some("<p>Sale!</p>".into()),
        footer_html: Some("<p>Support 24/7</p>".into()),
    })
    .await?;

    for path in [
        "/".to_owned(),
        format!("/store/{}", catalog.category.slug),
        product_url(&catalog),
    ] {
        app.get(path)
            .await
            .assert_inertia()
            .equals("store_content.header_html", "<p>Sale!</p>")
            .equals("store_content.footer_html", "<p>Support 24/7</p>");
    }

    Ok(())
}

#[laravel::test]
async fn admins_may_preview_hidden_catalog_pages(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let customer = User::factory().create().await?;
    let category = Category::factory().hidden().create().await?;
    let product = create!(Product::factory() { category: &category }).await?;
    let category_url = format!("/store/{}", category.slug);
    let product_url = format!("/store/{}/{}", category.slug, product.slug);

    app.get(&category_url).acting_as(&customer).await.assert_not_found();
    app.get(&product_url).acting_as(&customer).await.assert_not_found();

    app.get(&category_url)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("category.is_visible", false);
    app.get(&product_url)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("is_preview", true);

    Ok(())
}
