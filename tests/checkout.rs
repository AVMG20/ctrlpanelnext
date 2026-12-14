mod support;

use app::billing::ledger::{self, Entry};
use app::billing::{self, Credits};
use app::models::{
    Allocation, CreditTransaction, GameTemplate, Product, ProductOption, ProductOptionValue, Server, ServerStatus,
    TemplateVariable, TransactionKind, User,
};
use app::runtime::spec;
use laravel::db::Json;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use support::FakeDocker;

/// A Minecraft-like product priced at 7.3 credits a month (0.01 an hour) with a 1 credit setup
/// fee, a "software" option, and three free ports.
async fn product() -> laravel::Result<Product> {
    let template = create!(GameTemplate::factory() {
        docker_image: "itzg/minecraft-server:latest",
        stop_command: "stop",
        port_env: "SERVER_PORT",
        container_port: 25565_u16,
        data_path: "/data",
        variables: Json(vec![
            TemplateVariable {
                key: "TYPE".into(),
                label: "Software".into(),
                default: "VANILLA".into(),
                ..Default::default()
            },
            TemplateVariable {
                key: "MEMORY".into(),
                label: "Heap".into(),
                default: "{{heap_mb}}M".into(),
                ..Default::default()
            },
        ]),
    })
    .await?;
    let product = create!(Product::factory() {
        game_template: &template,
        price_per_month: Credits::from_units(7_300),
        setup_fee: Credits::from_credits(1),
    })
    .await?;
    let option = create!(ProductOption::factory() {
        product: &product,
        name: "Software",
        env_key: "TYPE",
        is_required: true,
    })
    .await?;
    create!(ProductOptionValue::factory() {
        product_option: &option,
        label: "Vanilla",
        value: "VANILLA",
        is_default: true,
    })
    .await?;
    create!(ProductOptionValue::factory() {
        product_option: &option,
        label: "Paper",
        value: "PAPER",
        price_per_month: Credits::from_credits(1),
    })
    .await?;
    Allocation::factory().count(3).create().await?;

    Ok(product)
}

async fn customer(credits: i64) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    ledger::record(
        &user,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(credits), "Deposit"),
    )
    .await?;

    User::find_or_fail(user.id).await
}

async fn paper(product: &Product) -> laravel::Result<ProductOptionValue> {
    let option = product.options().first().await?.expect("an option");

    Ok(option
        .values()
        .filter(ProductOptionValue::value.eq("PAPER"))
        .first()
        .await?
        .expect("paper"))
}

fn order(options: serde_json::Value) -> serde_json::Value {
    json!({
        "name": "My world",
        "order_key": laravel::str::uuid(),
        "options": options,
        "addons": {},
    })
}

#[laravel::test]
async fn the_checkout_page_shows_the_quote_and_the_balance_after(app: Application) -> laravel::Result<()> {
    let product = product().await?;
    let user = customer(10).await?;
    let paper = paper(&product).await?;

    app.get(format!(
        "/checkout/{}?options[{}]={}",
        product.slug, paper.product_option_id, paper.id
    ))
    .acting_as(&user)
    .await
    .assert_ok()
    .assert_inertia()
    .component("Checkout/Show")
    .equals("quote.monthly", 8_300)
    .equals("quote.setup_fee", 1_000)
    .equals("costs.can_afford", true)
    .equals("selection_error", json!(null))
    .has("order_key");

    Ok(())
}

#[laravel::test]
async fn ordering_creates_a_billed_server_and_installs_it(app: Application) -> laravel::Result<()> {
    support::scratch_storage().await?;
    let docker = FakeDocker::install(&app);
    let product = product().await?;
    let user = customer(10).await?;
    let paper = paper(&product).await?;
    let option_id = paper.product_option_id.to_string();

    let response = app
        .post(format!("/checkout/{}", product.slug))
        .acting_as(&user)
        .json(order(json!({ option_id: paper.id })))
        .await;

    let server = Server::query()
        .filter(Server::user_id.eq(user.id))
        .first()
        .await?
        .expect("a server");
    response.assert_redirect_to(format!("/servers/{}", server.uuid));

    assert_eq!(server.name, "My world");
    assert_eq!(server.status, ServerStatus::Active, "the install ran");
    assert_eq!(server.price_per_month, Credits::from_units(8_300));
    assert_eq!(server.limits, product.limits);
    assert_eq!(server.image, "itzg/minecraft-server:latest");
    assert_eq!(server.configuration.options[0].value, "PAPER");

    let ports = server.allocations().get().await?;
    assert_eq!(ports.len(), 1);
    assert!(ports[0].is_primary);
    assert_eq!(server.environment.get("TYPE").map(String::as_str), Some("PAPER"));
    assert_eq!(server.environment.get("MEMORY").map(String::as_str), Some("1740M"));
    assert_eq!(server.environment.get("SERVER_PORT"), Some(&ports[0].port.to_string()));

    let started = server.billing_started_at.expect("billing started");
    assert_eq!(server.billed_until, Some(started.plus(1.hour())));
    let entries = CreditTransaction::query()
        .filter(CreditTransaction::user_id.eq(user.id))
        .get()
        .await?;
    let kinds: Vec<_> = entries.iter().map(|entry| entry.kind).collect();
    assert_eq!(
        kinds,
        [
            TransactionKind::Deposit,
            TransactionKind::SetupFee,
            TransactionKind::ServerCharge
        ]
    );
    assert!(ledger::is_balanced(&user).await?);

    let container = docker.container(&spec::container_name(&server)).expect("a container");
    assert!(container.running);

    Ok(())
}

#[laravel::test]
async fn too_few_credits_is_a_402_and_changes_nothing(app: Application) -> laravel::Result<()> {
    FakeDocker::install(&app);
    let product = product().await?;
    let user = customer(1).await?;

    app.post(format!("/checkout/{}", product.slug))
        .acting_as(&user)
        .json(order(json!({})))
        .await
        .assert_status(402);

    assert_nothing_ordered(&user, 0).await
}

#[laravel::test]
async fn a_tampered_selection_is_a_422(app: Application) -> laravel::Result<()> {
    FakeDocker::install(&app);
    let product = product().await?;
    let other = product_option_of_another_product().await?;
    let user = customer(10).await?;

    app.post(format!("/checkout/{}", product.slug))
        .acting_as(&user)
        .json(order(json!({ other.to_string(): 1 })))
        .await
        .assert_unprocessable()
        .assert_invalid(&["selection"]);

    assert_nothing_ordered(&user, 0).await
}

#[laravel::test]
async fn submitting_the_same_order_twice_orders_once(app: Application) -> laravel::Result<()> {
    support::scratch_storage().await?;
    FakeDocker::install(&app);
    let product = product().await?;
    let user = customer(10).await?;
    let form = order(json!({}));

    for _ in 0..2 {
        app.post(format!("/checkout/{}", product.slug))
            .acting_as(&user)
            .json(form.clone())
            .await
            .assert_redirect();
    }

    assert_eq!(user.servers().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn without_free_ports_nothing_is_charged(app: Application) -> laravel::Result<()> {
    FakeDocker::install(&app);
    let product = product().await?;
    let user = customer(10).await?;
    let holder = Server::factory().create().await?;
    update!(Allocation::query() { server_id: Some(holder.id) }).await?;

    app.post(format!("/checkout/{}", product.slug))
        .acting_as(&user)
        .json(order(json!({})))
        .await
        .assert_status(503);

    assert_nothing_ordered(&user, 3).await
}

#[laravel::test]
async fn an_offline_node_takes_no_orders(app: Application) -> laravel::Result<()> {
    let docker = FakeDocker::install(&app);
    docker.go_offline();
    let product = product().await?;
    let user = customer(10).await?;

    app.post(format!("/checkout/{}", product.slug))
        .acting_as(&user)
        .json(order(json!({})))
        .await
        .assert_status(503);

    assert_nothing_ordered(&user, 0).await
}

#[laravel::test]
async fn limited_stock_is_taken_by_each_order(app: Application) -> laravel::Result<()> {
    support::scratch_storage().await?;
    FakeDocker::install(&app);
    let mut product = product().await?;
    update!(product { stock: Some(1) }).await?;
    let user = customer(20).await?;

    app.post(format!("/checkout/{}", product.slug))
        .acting_as(&user)
        .json(order(json!({})))
        .await
        .assert_redirect();
    assert_eq!(Product::find_or_fail(product.id).await?.stock, Some(0));

    app.post(format!("/checkout/{}", product.slug))
        .acting_as(&user)
        .json(order(json!({})))
        .await
        .assert_unprocessable();
    assert_eq!(user.servers().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn cancelling_removes_the_container_and_returns_the_stock(app: Application) -> laravel::Result<()> {
    support::scratch_storage().await?;
    let docker = FakeDocker::install(&app);
    let mut product = product().await?;
    update!(product { stock: Some(0) }).await?;
    let user = customer(20).await?;
    let mut server = create!(Server::factory() {
        user: &user,
        product: &product,
        game_template_id: product.game_template_id,
    })
    .await?;
    billing::start(&mut server).await?;
    let name = spec::container_name(&server);
    docker.put_running(&name);

    billing::cancel(&mut server, laravel::now().timestamp()).await?;

    assert_eq!(Product::find_or_fail(product.id).await?.stock, Some(1));
    assert!(docker.container(&name).is_none(), "the container is removed");
    let server = Server::find_or_fail(server.id).await?;
    assert_eq!(server.status, ServerStatus::Cancelled, "the record stays");
    assert!(ledger::is_balanced(&user).await?);

    Ok(())
}

async fn product_option_of_another_product() -> laravel::Result<u64> {
    let other = Product::factory().create().await?;

    Ok(create!(ProductOption::factory() { product: &other }).await?.id)
}

/// No server, no charge, and no port claimed beyond the `held` ones other servers had.
async fn assert_nothing_ordered(user: &User, held: u64) -> laravel::Result<()> {
    assert_eq!(user.servers().count().await?, 0);
    assert_eq!(user.credit_transactions().count().await?, 1, "only the deposit");
    assert!(ledger::is_balanced(user).await?);
    assert_eq!(
        Allocation::query()
            .filter(Allocation::server_id.is_not_null())
            .count()
            .await?,
        held
    );

    Ok(())
}
