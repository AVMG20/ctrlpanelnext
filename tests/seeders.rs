use app::billing::{Credits, ledger};
use app::models::{Addon, Allocation, Category, GameTemplate, Product, ProductOption, User};
use app::seeders;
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
    assert_eq!(Addon::query().count().await?, 4);
    assert_eq!(Allocation::query().count().await?, 101);

    let stone = Product::first_where(Product::slug.eq("minecraft-stone"))
        .await?
        .expect("stone");
    assert_eq!(stone.addons().count().await?, 4);
    assert_eq!(stone.options().count().await?, 3);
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
        .has_count("product.options", 3)
        .has_count("product.addons", 4);

    Ok(())
}
