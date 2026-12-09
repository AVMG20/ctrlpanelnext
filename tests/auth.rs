use app::models::{Product, User};
use laravel::auth::ResetPasswordEmail;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_auth_pages_render_for_guests(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login");
    app.get("/register")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Register");
    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/ForgotPassword");
    app.get("/reset-password/some-token?email=taylor%40example.com")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/ResetPassword")
        .equals("token", "some-token")
        .equals("email", "taylor@example.com");
}

#[laravel::test]
async fn signed_in_users_are_sent_away_from_the_login_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/login")
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn users_can_log_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .form([
            ("email", user.email.as_str()),
            ("password", "password"),
            ("remember", "1"),
        ])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn login_emails_are_case_insensitive(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;

    app.post("/login")
        .form([("email", "Taylor@Example.com"), ("password", "password")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn wrong_passwords_are_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .from("/login")
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn guests_return_to_checkout_after_logging_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let product = Product::factory().create().await?;
    let checkout = format!("/checkout/{}", product.slug);

    let visit = app.get(&checkout).await;
    visit.assert_redirect_to("/login");

    app.post("/login")
        .with_cookies_from(&visit)
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_contains(&checkout)
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn guests_return_to_checkout_after_registering(app: Application) -> laravel::Result<()> {
    let product = Product::factory().create().await?;
    let checkout = format!("/checkout/{}", product.slug);

    let visit = app.get(&checkout).await;

    app.post("/register")
        .with_cookies_from(&visit)
        .form([
            ("name", "Taylor"),
            ("email", "taylor@example.com"),
            ("password", "secret-password"),
            ("password_confirmation", "secret-password"),
        ])
        .await
        .assert_redirect_contains(&checkout)
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn visitors_can_register(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .form([
            ("name", "Taylor"),
            ("email", "Taylor@Example.com"),
            ("password", "secret-password"),
            ("password_confirmation", "secret-password"),
        ])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated();

    let user = User::first_where(User::email.eq("taylor@example.com"))
        .await?
        .expect("registered user");
    assert!(!user.is_admin);
    assert_eq!(user.balance.units(), 0);

    Ok(())
}

#[laravel::test]
async fn registration_requires_a_unique_email_and_confirmed_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/register")
        .from("/register")
        .form([
            ("name", "Taylor"),
            ("email", user.email.as_str()),
            ("password", "secret-password"),
            ("password_confirmation", "different"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email", "password"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn registration_cannot_grant_admin(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .form([
            ("name", "Mallory"),
            ("email", "mallory@example.com"),
            ("password", "secret-password"),
            ("password_confirmation", "secret-password"),
            ("is_admin", "1"),
            ("balance", "1000000"),
        ])
        .await
        .assert_redirect();

    let user = User::first_where(User::email.eq("mallory@example.com"))
        .await?
        .expect("registered user");
    assert!(!user.is_admin);
    assert_eq!(user.balance.units(), 0);

    Ok(())
}

#[laravel::test]
async fn users_can_log_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn users_can_reset_their_password(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .from("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect_back()
        .assert_session_has("status", "If that email has an account, we've sent it a reset link.");

    let emails = mail.queued::<ResetPasswordEmail>();
    let token = emails[0].mailable().token.clone();

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "new-password"),
            ("password_confirmation", "new-password"),
        ])
        .await
        .assert_redirect_to("/login");

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "new-password")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}
