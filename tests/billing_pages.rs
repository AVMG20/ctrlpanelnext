use app::billing::ledger::{self, Entry};
use app::billing::{self, Credits};
use app::models::{Server, ServerStatus, TransactionKind, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn customer_with_server(credits: i64, monthly: Credits) -> laravel::Result<(User, Server)> {
    let user = User::factory().create().await?;
    ledger::record(
        &user,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(credits), "Top up"),
    )
    .await?;
    let mut server =
        create!(Server::factory().active() { user: &user, name: "Survival", price_per_month: monthly }).await?;
    billing::start(&mut server).await?;

    Ok((User::find_or_fail(user.id).await?, server))
}

#[laravel::test]
async fn the_billing_page_shows_balance_burn_rate_servers_and_ledger(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (user, server) = customer_with_server(10, Credits::from_credits(73)).await?;

    app.get("/billing")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Billing/Index")
        .equals("balance", 9_900)
        .equals("balance_formatted", "9.900")
        .equals("burn.monthly_formatted", "73.000")
        .equals("burn.hourly_formatted", "0.100")
        .equals("burn.hours_left", 99)
        .equals("burn.is_low", false)
        .has_count("servers", 1)
        .equals("servers.0.uuid", server.uuid.to_string())
        .equals("servers.0.hourly_formatted", "0.100")
        .equals("servers.0.refund_formatted", "0.100")
        .has_count("transactions.data", 2)
        .equals("transactions.data.0.kind", "server_charge")
        .equals("transactions.data.0.amount", -100)
        .equals("transactions.data.0.server", "Survival")
        .equals("transactions.data.0.balance_after_formatted", "9.900");

    Ok(())
}

#[laravel::test]
async fn the_billing_page_flags_a_low_balance(app: Application) -> laravel::Result<()> {
    let (user, _) = customer_with_server(1, Credits::from_credits(73)).await?;

    app.get("/billing")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("burn.is_low", true)
        .equals("burn.hours_left", 9);

    Ok(())
}

#[laravel::test]
async fn customers_cancel_their_server_for_the_previewed_refund(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (user, server) = customer_with_server(10, Credits::from_credits(73)).await?;
    app.travel(30.minutes());
    let previewed_at = laravel::now().timestamp();
    let refund = billing::preview_cancellation(&server, previewed_at).refund;

    app.travel(3.minutes());
    app.post(format!("/billing/servers/{}/cancellation", server.uuid))
        .acting_as(&user)
        .from("/billing")
        .json(json!({ "previewed_at": previewed_at }))
        .await
        .assert_redirect_to("/billing");

    let server = Server::find_or_fail(server.id).await?;
    assert_eq!(server.status, ServerStatus::Cancelled);
    assert_eq!(refund, Credits::from_units(50));
    assert_eq!(User::find_or_fail(user.id).await?.balance, Credits::from_units(9_950));
    assert!(ledger::is_balanced(&user).await?);

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_cancel_a_server(app: Application) -> laravel::Result<()> {
    let (_, server) = customer_with_server(10, Credits::from_credits(73)).await?;
    let stranger = User::factory().create().await?;

    app.post(format!("/billing/servers/{}/cancellation", server.uuid))
        .acting_as(&stranger)
        .form([("previewed_at", "")])
        .await
        .assert_not_found();

    assert_eq!(Server::find_or_fail(server.id).await?.status, ServerStatus::Active);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_cancel_a_server(app: Application) -> laravel::Result<()> {
    let server = Server::factory().create().await?;

    app.post(format!("/billing/servers/{}/cancellation", server.uuid))
        .await
        .assert_redirect_to("/login");

    Ok(())
}
