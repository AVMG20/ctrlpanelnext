use app::models::Setting;
use app::settings::{Billing, Branding, ThemePreset};
use laravel::testing::prelude::*;

#[laravel::test]
async fn unsaved_settings_fall_back_to_defaults(_app: Application) -> laravel::Result<()> {
    assert_eq!(Setting::get::<Billing>().await?, Billing::default());

    Ok(())
}

#[laravel::test]
async fn settings_round_trip_and_overwrite(app: Application) -> laravel::Result<()> {
    let mut branding = Branding {
        store_name: "Blocky Hosting".into(),
        theme: ThemePreset::Emerald,
        ..Branding::default()
    };

    Setting::put(&branding).await?;
    branding.store_name = "Blocky".into();
    Setting::put(&branding).await?;

    assert_eq!(Setting::get::<Branding>().await?, branding);
    app.assert_database_count("settings", 1).await;

    Ok(())
}

#[laravel::test]
async fn branding_is_shared_with_every_page(app: Application) -> laravel::Result<()> {
    Setting::put(&Branding {
        store_name: "Blocky".into(),
        theme: ThemePreset::Ocean,
        ..Branding::default()
    })
    .await?;

    app.get("/")
        .await
        .assert_inertia()
        .equals("branding.store_name", "Blocky")
        .equals("branding.theme", "ocean")
        .equals("branding.logo_url", json!(null));

    app.get("/").await.assert_head().title("Blocky");
    app.get("/login").await.assert_head().title("Log in · Blocky");

    Ok(())
}
