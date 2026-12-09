use app::models::{Setting, User};
use app::settings::{Branding, StoreContent, ThemePreset};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn admins_rename_the_store_and_pick_a_theme(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.put("/admin/settings/branding")
        .acting_as(&admin)
        .json(json!({ "store_name": "Blocky", "theme": "emerald" }))
        .await
        .assert_redirect();

    let branding = Setting::get::<Branding>().await?;
    assert_eq!(branding.store_name, "Blocky");
    assert_eq!(branding.theme, ThemePreset::Emerald);

    app.put("/admin/settings/branding")
        .acting_as(&admin)
        .json(json!({ "store_name": "", "theme": "neon" }))
        .await
        .assert_invalid(&["store_name", "theme"]);

    Ok(())
}

#[laravel::test]
async fn branding_images_are_uploaded_replaced_and_removed(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = User::factory().admin().create().await?;
    let fields = [("store_name", "Blocky"), ("theme", "ocean")];

    app.put("/admin/settings/branding")
        .acting_as(&admin)
        .form(fields)
        .attach("logo", Attachment::fake_image("logo.png", 200, 50))
        .attach("favicon", Attachment::fake_image("favicon.png", 32, 32))
        .await
        .assert_redirect();

    let first = Setting::get::<Branding>().await?;
    let logo = first.logo_path.clone().unwrap();
    let favicon = first.favicon_path.clone().unwrap();
    disk.assert_exists(&logo).await;
    disk.assert_exists(&favicon).await;
    assert_eq!(first.icon_path, None);

    app.get("/")
        .await
        .assert_inertia()
        .satisfies("branding.logo_url", |url: String| {
            url.ends_with(&format!("/storage/{logo}"))
        })
        .satisfies("branding.favicon_url", |url: String| {
            url.ends_with(&format!("/storage/{favicon}"))
        });

    app.put("/admin/settings/branding")
        .acting_as(&admin)
        .form([("store_name", "Blocky"), ("theme", "ocean"), ("remove_favicon", "1")])
        .attach("logo", Attachment::fake_image("logo.png", 100, 25))
        .await
        .assert_redirect();

    let second = Setting::get::<Branding>().await?;
    disk.assert_missing(&logo).await;
    disk.assert_missing(&favicon).await;
    disk.assert_exists(second.logo_path.as_deref().unwrap()).await;
    assert_eq!(second.favicon_path, None);

    app.put("/admin/settings/branding")
        .acting_as(&admin)
        .form(fields)
        .attach(
            "icon",
            Attachment::from_data(b"<svg onload=\"alert(1)\"></svg>".to_vec(), "icon.svg"),
        )
        .await
        .assert_invalid(&["icon"]);

    Ok(())
}

#[laravel::test]
async fn store_content_is_sanitized(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.put("/admin/settings/store")
        .acting_as(&admin)
        .json(json!({
            "header_html": "<p>Spring sale<script>alert(1)</script></p>",
            "footer_html": "<p></p>",
        }))
        .await
        .assert_redirect();

    assert_eq!(
        Setting::get::<StoreContent>().await?,
        StoreContent {
            header_html: Some("<p>Spring sale</p>".into()),
            footer_html: None,
        }
    );

    Ok(())
}
