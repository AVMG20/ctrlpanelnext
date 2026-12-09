use app::models::{Setting, User};
use app::settings::Billing;
use laravel::testing::prelude::*;

#[laravel::test]
async fn admins_see_and_save_the_billing_settings(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/admin/settings/billing")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Settings/Billing")
        .equals("settings.grace_period_days", 7)
        .equals("settings.low_balance_warning_hours", 24);

    app.put("/admin/settings/billing")
        .acting_as(&admin)
        .form([
            ("grace_period_days", "3"),
            ("low_balance_warning_hours", "48"),
            ("minimum_balance_hours", "12"),
        ])
        .await
        .assert_redirect();

    assert_eq!(
        Setting::get::<Billing>().await?,
        Billing {
            grace_period_days: 3,
            low_balance_warning_hours: 48,
            minimum_balance_hours: 12,
        }
    );

    Ok(())
}

#[laravel::test]
async fn billing_settings_must_be_in_range(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.put("/admin/settings/billing")
        .acting_as(&admin)
        .form([
            ("grace_period_days", "0"),
            ("low_balance_warning_hours", "-1"),
            ("minimum_balance_hours", "9000"),
        ])
        .await
        .assert_invalid(&[
            "grace_period_days",
            "low_balance_warning_hours",
            "minimum_balance_hours",
        ]);

    assert_eq!(Setting::get::<Billing>().await?, Billing::default());

    Ok(())
}

#[laravel::test]
async fn customers_cannot_change_billing_settings(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    app.get("/admin/settings/billing")
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.put("/admin/settings/billing")
        .acting_as(&customer)
        .form([
            ("grace_period_days", "1"),
            ("low_balance_warning_hours", "0"),
            ("minimum_balance_hours", "0"),
        ])
        .await
        .assert_forbidden();

    Ok(())
}
