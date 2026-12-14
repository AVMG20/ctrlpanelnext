use app::billing::{Credits, ledger};
use app::models::{
    Addon, Allocation, Category, GameTemplate, Product, ProductOption, ProductOptionValue, Server, User,
};
use app::seeders;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_demo_seed_builds_a_complete_store(app: Application) -> laravel::Result<()> {
    app.seed(seeders::database).await;

    let admin = User::first_where(User::email.eq("admin@example.com"))
        .await?
        .expect("admin");
    let customer = User::first_where(User::email.eq("demo@example.com"))
        .await?
        .expect("customer");
    assert!(admin.is_admin);
    assert!(!customer.is_admin);
    assert_eq!(customer.balance, Credits::from_credits(50));
    assert!(ledger::is_balanced(&admin).await? && ledger::is_balanced(&customer).await?);

    assert_eq!(GameTemplate::query().count().await?, 5);
    assert_eq!(Category::query().count().await?, 5);
    assert_eq!(Product::query().count().await?, 15);
    assert_eq!(Addon::query().count().await?, 2);
    assert_eq!(Allocation::query().count().await?, 101);

    let stone = Product::first_where(Product::slug.eq("minecraft-stone"))
        .await?
        .expect("stone");
    assert_eq!(stone.addons().count().await?, 2);
    assert_eq!(stone.options().count().await?, 2);
    let software = stone
        .options()
        .filter(ProductOption::env_key.eq("TYPE"))
        .first()
        .await?
        .expect("software");
    assert_eq!(software.values().count().await?, 6);

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("categories", 5);
    app.get("/store/minecraft/minecraft-stone")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("product.options", 2)
        .has_count("product.addons", 2);

    let jarl = Product::first_where(Product::slug.eq("valheim-jarl"))
        .await?
        .expect("jarl");
    assert_eq!(jarl.addons().count().await?, 1);
    app.get("/store/valheim/valheim-jarl")
        .await
        .assert_inertia()
        .equals("product.options.0.type", "toggle")
        .has_count("product.options.0.values", 2)
        .equals("product.options.0.values.1.price_per_month", 500)
        .equals("category.image_url", "/images/games/valheim.webp")
        .equals("category.icon", "/images/games/valheim-icon.webp");

    for (path, options) in [
        ("/store/minecraft-bedrock/bedrock-pebble", 1),
        ("/store/terraria/terraria-guide", 1),
        ("/store/palworld/palworld-lamball", 0),
    ] {
        app.get(path)
            .await
            .assert_inertia()
            .has_count("product.options", options);
    }

    Ok(())
}

#[laravel::test]
async fn the_demo_seed_orders_no_servers(app: Application) -> laravel::Result<()> {
    app.seed(seeders::database).await;
    app.seed(seeders::database).await;

    let customer = User::first_where(User::email.eq("demo@example.com"))
        .await?
        .expect("customer");
    assert_eq!(Server::query().count().await?, 0, "servers come from real orders");
    assert!(ledger::is_balanced(&customer).await?);

    Ok(())
}

#[laravel::test]
async fn seeding_prunes_obsolete_demo_options(app: Application) -> laravel::Result<()> {
    let stone = create!(Product::factory() { slug: "minecraft-stone" }).await?;
    let difficulty = create!(ProductOption::factory() { product: &stone, env_key: "DIFFICULTY" }).await?;
    let software = create!(ProductOption::factory() { product: &stone, env_key: "TYPE" }).await?;
    let stale = create!(ProductOptionValue::factory() { product_option: &software, value: "BUKKIT" }).await?;

    app.seed(seeders::catalog).await;

    app.assert_model_missing(&difficulty).await;
    app.assert_model_missing(&stale).await;
    assert_eq!(stone.options().count().await?, 2);
    assert_eq!(software.values().count().await?, 6);

    Ok(())
}
