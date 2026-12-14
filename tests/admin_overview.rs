use app::billing::ledger::Entry;
use app::billing::{self, Credits};
use app::models::{Product, Server, TransactionKind, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn deposit(user: &User, credits: i64) -> laravel::Result<()> {
    billing::add_credits(
        user,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(credits), "Top up"),
    )
    .await?;

    Ok(())
}

#[laravel::test]
async fn the_overview_compares_the_last_30_days_with_the_30_before(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let product = create!(Product::factory() { name: "Dirt" }).await?;
    deposit(&customer, 10).await?;
    let mut server = create!(Server::factory().active() {
        user: &customer,
        product_id: product.id,
        price_per_month: Credits::from_credits(73),
    })
    .await?;
    billing::start(&mut server).await?;

    app.travel(31.days());
    let admin = User::factory().admin().create().await?;
    deposit(&customer, 20).await?;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Overview")
        .equals("stats.deposits.amount_formatted", "20")
        .equals("stats.deposits.previous_formatted", "10")
        .equals("stats.deposits.change_percent", 100)
        .equals("stats.revenue.amount_formatted", "0")
        .equals("stats.revenue.previous_formatted", "0.1")
        .equals("stats.revenue.change_percent", -100)
        .equals("stats.servers.active", 1)
        .equals("stats.servers.total", 1)
        .equals("stats.servers.monthly_formatted", "73")
        .equals("stats.users.total", 2)
        .equals("stats.users.new", 1)
        .has_count("revenue", 30)
        .has_count("signups", 30)
        .equals("signups.29.count", 1)
        .equals("servers_by_status.0.status", "active")
        .equals("servers_by_status.0.count", 1)
        .has_count("top_products", 1)
        .equals("top_products.0.name", "Dirt")
        .equals("top_products.0.servers", 1);

    Ok(())
}

#[laravel::test]
async fn the_overview_shows_an_empty_store(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("stats.revenue.amount_formatted", "0")
        .equals("stats.revenue.change_percent", serde_json::Value::Null)
        .equals("stats.servers.active", 0)
        .has_count("revenue", 30)
        .equals("revenue.29.amount", 0)
        .has_count("servers_by_status", 0)
        .has_count("top_products", 0);

    Ok(())
}
