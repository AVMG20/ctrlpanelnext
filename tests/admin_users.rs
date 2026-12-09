use app::billing::ledger;
use app::billing::{self, Credits};
use app::models::{Server, ServerStatus, User};
use app::notifications::CreditsAdjusted;
use laravel::model::create;
use laravel::notification;
use laravel::testing::prelude::*;

#[laravel::test]
async fn admins_search_users_with_their_balance_and_server_count(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let alice = create!(User::factory() { name: "Alice Blocks", email: "alice@example.com" }).await?;
    create!(User::factory() { name: "Bob Creeper", email: "bob@example.com" }).await?;
    create!(Server::factory() { user: &alice }).await?;

    app.get("/admin/users?search=alice")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Users/Index")
        .equals("filters.search", "alice")
        .has_count("users.data", 1)
        .equals("users.data.0.email", "alice@example.com")
        .equals("users.data.0.servers_count", 1)
        .equals("users.data.0.balance_formatted", "0.000");

    Ok(())
}

#[laravel::test]
async fn admins_see_a_users_servers_and_ledger(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;
    create!(Server::factory() { user: &user, name: "Skyblock" }).await?;
    billing::adjust(&user, Credits::from_credits(5), "Welcome bonus").await?;

    app.get(format!("/admin/users/{}", user.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Users/Show")
        .equals("user.id", user.id)
        .equals("user.balance_formatted", "5.000")
        .equals("servers.0.name", "Skyblock")
        .equals("transactions.data.0.description", "Welcome bonus");

    Ok(())
}

#[laravel::test]
async fn admins_update_a_users_profile(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;

    app.put(format!("/admin/users/{}", user.id))
        .acting_as(&admin)
        .json(json!({ "name": "Steve", "email": "Steve@Example.com", "is_admin": true }))
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    assert_eq!(user.name, "Steve");
    assert_eq!(user.email, "steve@example.com");
    assert!(user.is_admin);

    Ok(())
}

#[laravel::test]
async fn admins_cannot_take_an_email_in_use_or_remove_their_own_access(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let other = User::factory().create().await?;

    app.put(format!("/admin/users/{}", admin.id))
        .acting_as(&admin)
        .json(json!({ "name": admin.name, "email": other.email, "is_admin": true }))
        .await
        .assert_invalid(&["email"]);

    app.put(format!("/admin/users/{}", admin.id))
        .acting_as(&admin)
        .json(json!({ "name": admin.name, "email": admin.email, "is_admin": false }))
        .await
        .assert_invalid(&["is_admin"]);

    assert!(User::find_or_fail(admin.id).await?.is_admin);

    Ok(())
}

#[laravel::test]
async fn admins_adjust_credits_with_a_reason_and_the_user_is_notified(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;
    let notifications = notification::fake();

    app.post(format!("/admin/users/{}/credit-adjustments", user.id))
        .acting_as(&admin)
        .from(&format!("/admin/users/{}", user.id))
        .form([("amount", "12.5"), ("reason", "Bank transfer #1042")])
        .await
        .assert_redirect_back();
    app.post(format!("/admin/users/{}/credit-adjustments", user.id))
        .acting_as(&admin)
        .form([("amount", "-2.125"), ("reason", "Chargeback")])
        .await
        .assert_redirect();

    app.assert_database_has(
        "credit_transactions",
        json!({ "user_id": user.id, "kind": "admin_adjustment", "amount": 12_500, "description": "Bank transfer #1042" }),
    )
    .await;
    assert_eq!(User::find_or_fail(user.id).await?.balance, Credits::from_units(10_375));
    assert!(ledger::is_balanced(&user).await?);
    notifications.assert_sent_to_where::<CreditsAdjusted>(&user, |sent| {
        sent.notification().amount == Credits::from_units(12_500)
    });
    notifications.assert_sent_times::<CreditsAdjusted>(2);

    Ok(())
}

#[laravel::test]
async fn adding_credits_resumes_a_server_suspended_for_unpaid_credits(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let server = Server::factory().suspended().create().await?;

    app.post(format!("/admin/users/{}/credit-adjustments", server.user_id))
        .acting_as(&admin)
        .form([("amount", "10"), ("reason", "Top up")])
        .await
        .assert_redirect();

    assert_eq!(Server::find_or_fail(server.id).await?.status, ServerStatus::Active);

    Ok(())
}

#[laravel::test]
async fn credit_adjustments_need_a_nonzero_amount_and_a_reason(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;

    for (amount, reason, invalid) in [
        ("0", "Nothing", "amount"),
        ("1.2345", "Too precise", "amount"),
        ("abc", "Not a number", "amount"),
        ("5", "", "reason"),
    ] {
        app.post(format!("/admin/users/{}/credit-adjustments", user.id))
            .acting_as(&admin)
            .form([("amount", amount), ("reason", reason)])
            .await
            .assert_invalid(&[invalid]);
    }

    assert_eq!(user.credit_transactions().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn customers_cannot_manage_users_or_credits(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    app.get(format!("/admin/users/{}", customer.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.put(format!("/admin/users/{}", customer.id))
        .acting_as(&customer)
        .json(json!({ "name": "Me", "email": customer.email, "is_admin": true }))
        .await
        .assert_forbidden();
    app.post(format!("/admin/users/{}/credit-adjustments", customer.id))
        .acting_as(&customer)
        .form([("amount", "1000"), ("reason", "Free money")])
        .await
        .assert_forbidden();

    assert_eq!(User::find_or_fail(customer.id).await?.balance, Credits::ZERO);
    assert!(!User::find_or_fail(customer.id).await?.is_admin);

    Ok(())
}
