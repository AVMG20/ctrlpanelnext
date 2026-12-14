use app::models::{GameTemplate, Product, ProductOption, User};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

const VALHEIM: &str = include_str!("../templates/valheim.json");

async fn admin() -> laravel::Result<User> {
    User::factory().admin().create().await
}

#[laravel::test]
async fn previews_describe_a_new_template(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.post("/admin/game-template-previews")
        .acting_as(&admin)
        .json(json!({ "template": VALHEIM }))
        .await
        .assert_ok()
        .assert_json(json!({
            "name": "Valheim",
            "slug": "valheim",
            "image": "lloesche/valheim-server:latest",
            "existing": null,
            "order_options": [{ "label": "BepInEx mod support", "choices": 2, "required": false }],
        }))
        .assert_json_path_where("variables", |count: u64| count > 0);

    assert_eq!(GameTemplate::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn previews_name_the_template_an_import_would_update(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let template = create!(GameTemplate::factory() { slug: "valheim", name: "Old Valheim" }).await?;
    let product = create!(Product::factory() { game_template: &template, name: "Viking" }).await?;
    create!(ProductOption::factory() { product: &product, name: "Map seed", env_key: "SEED" }).await?;

    app.post("/admin/game-template-previews")
        .acting_as(&admin)
        .json(json!({ "template": VALHEIM }))
        .await
        .assert_ok()
        .assert_json(json!({
            "existing": { "id": template.id, "name": "Old Valheim", "products_count": 1 },
            "orphaned_options": ["Viking: Map seed (SEED)"],
        }));

    Ok(())
}

#[laravel::test]
async fn previews_list_every_problem_by_its_path(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let mut file: Value = serde_json::from_str(VALHEIM)?;
    file["slug"] = "Valheim!".into();
    file["variables"][0]["default"] = "{{ram}}".into();

    app.post("/admin/game-template-previews")
        .acting_as(&admin)
        .json(json!({ "template": file.to_string() }))
        .await
        .assert_status(422)
        .assert_invalid(&["slug", "variables.0.default"]);

    app.post("/admin/game-template-previews")
        .acting_as(&admin)
        .json(json!({ "template": "{ not json" }))
        .await
        .assert_status(422)
        .assert_invalid(&["template"]);

    Ok(())
}

#[laravel::test]
async fn previews_download_https_links(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let http = client::fake()
        .with("templates.example.com/valheim.json", VALHEIM)
        .with("templates.example.com/huge.json", "x".repeat(300 * 1024))
        .prevent_stray_requests();

    app.post("/admin/game-template-previews")
        .acting_as(&admin)
        .json(json!({ "url": "https://templates.example.com/valheim.json" }))
        .await
        .assert_ok()
        .assert_json_path("slug", "valheim")
        .assert_json_path("template", VALHEIM);

    app.post("/admin/game-template-previews")
        .acting_as(&admin)
        .json(json!({ "url": "https://templates.example.com/huge.json" }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("url", "larger than 256 KB")]);

    app.post("/admin/game-template-previews")
        .acting_as(&admin)
        .json(json!({ "url": "http://templates.example.com/valheim.json" }))
        .await
        .assert_status(422)
        .assert_invalid(&["url"]);

    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test]
async fn importing_creates_the_template(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.post("/admin/game-template-imports")
        .acting_as(&admin)
        .form([("template", VALHEIM)])
        .await
        .assert_redirect_to("/admin/game-templates");

    let template = GameTemplate::first_where(GameTemplate::slug.eq("valheim"))
        .await?
        .expect("imported");
    assert_eq!(template.name, "Valheim");
    assert_eq!(template.docker_image, "lloesche/valheim-server:latest");
    assert!(template.is_active);

    Ok(())
}

#[laravel::test]
async fn importing_an_existing_slug_updates_that_template(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let template = create!(GameTemplate::factory() {
        slug: "valheim",
        name: "Old Valheim",
        docker_image: "someone/old-valheim:latest",
        startup_command: "./start.sh",
    })
    .await?;

    app.post("/admin/game-template-imports")
        .acting_as(&admin)
        .form([("template", VALHEIM)])
        .await
        .assert_redirect_to("/admin/game-templates");

    assert_eq!(GameTemplate::query().count().await?, 1);
    let template = GameTemplate::find_or_fail(template.id).await?;
    assert_eq!(template.name, "Valheim");
    assert_eq!(template.docker_image, "lloesche/valheim-server:latest");
    assert_eq!(template.startup_command, None);

    Ok(())
}

#[laravel::test]
async fn invalid_files_are_not_imported(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let mut file: Value = serde_json::from_str(VALHEIM)?;
    file["port"]["container"] = 0.into();
    file["variables"][0]["key"] = "SERVER_PORT".into();

    app.post("/admin/game-template-imports")
        .acting_as(&admin)
        .form([("template", file.to_string())])
        .await
        .assert_redirect()
        .assert_invalid(&["port.container", "variables.0.key"]);

    assert_eq!(GameTemplate::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn customers_cannot_preview_or_import_templates(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    app.post("/admin/game-template-previews")
        .acting_as(&customer)
        .json(json!({ "template": VALHEIM }))
        .await
        .assert_forbidden();

    app.post("/admin/game-template-imports")
        .acting_as(&customer)
        .form([("template", VALHEIM)])
        .await
        .assert_forbidden();

    assert_eq!(GameTemplate::query().count().await?, 0);

    Ok(())
}
