use app::billing::Credits;
use app::models::{Addon, Category, Product, ProductOption, ProductOptionValue, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().create().await
}

async fn category() -> laravel::Result<Category> {
    create!(Category::factory() {
        name: "Valheim",
        slug: "valheim",
        content_before: "<p>Published intro</p>",
    })
    .await
}

fn category_draft() -> serde_json::Value {
    json!({
        "name": "Valheim Dedicated",
        "slug": "valheim",
        "description": "Draft description",
        "icon": "sword",
        "is_visible": true,
        "content_before": "<p onclick=\"steal()\">Draft intro</p>",
        "content_after": null,
        "remove_image": false,
    })
}

#[laravel::test]
async fn autosaving_a_category_keeps_the_published_fields(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = category().await?;

    app.put(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&admin)
        .json(category_draft())
        .await
        .assert_ok()
        .assert_json_path_where("saved_at", |saved_at: String| !saved_at.is_empty());

    let category = Category::find_or_fail(category.id).await?;
    assert_eq!(category.name, "Valheim");
    assert_eq!(category.content_before.as_deref(), Some("<p>Published intro</p>"));
    let draft = category.draft.clone().unwrap();
    assert_eq!(draft.name.as_deref(), Some("Valheim Dedicated"));
    assert_eq!(draft.content_before.as_deref(), Some("<p>Draft intro</p>"));

    app.get(format!("/admin/categories/{}/edit", category.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Categories/Form")
        .equals("category.name", "Valheim")
        .equals("draft.name", "Valheim Dedicated")
        .has("draft_saved_at");

    Ok(())
}

#[laravel::test]
async fn drafts_check_lengths_but_not_completeness(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = category().await?;

    app.put(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&admin)
        .json(json!({ "name": "", "slug": "" }))
        .await
        .assert_ok();

    app.put(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&admin)
        .json(json!({ "name": "x".repeat(256) }))
        .await
        .assert_status(422)
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn only_admins_save_drafts(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let category = category().await?;

    app.put(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&customer)
        .json(category_draft())
        .await
        .assert_forbidden();

    assert!(Category::find_or_fail(category.id).await?.draft.is_none());

    Ok(())
}

#[laravel::test]
async fn customers_never_see_category_drafts(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = User::factory().create().await?;
    let category = category().await?;
    app.put(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&admin)
        .json(category_draft())
        .await
        .assert_ok();

    app.get("/store/valheim?preview=1")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("category.name", "Valheim")
        .equals("category.content_before", "<p>Published intro</p>")
        .equals("draft_preview", json!(null));

    app.get("/store/valheim?preview=1")
        .acting_as(&customer)
        .await
        .assert_inertia()
        .equals("category.name", "Valheim");

    app.get(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.get(format!("/admin/categories/{}/draft", category.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn admins_preview_category_drafts(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = create!(Category::factory().hidden() { slug: "valheim", name: "Valheim" }).await?;
    app.put(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&admin)
        .json(category_draft())
        .await
        .assert_ok();

    app.get(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Store/Category")
        .equals("category.name", "Valheim Dedicated")
        .equals("category.content_before", "<p>Draft intro</p>")
        .equals("category.slug", "valheim")
        .equals(
            "draft_preview.edit_url",
            format!("/admin/categories/{}/edit", category.id),
        );

    app.get("/store/valheim")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("category.name", "Valheim")
        .equals("draft_preview", json!(null));

    Ok(())
}

#[laravel::test]
async fn saving_a_category_publishes_and_clears_its_draft(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = category().await?;
    app.put(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&admin)
        .json(category_draft())
        .await
        .assert_ok();

    app.put(format!("/admin/categories/{}", category.id))
        .acting_as(&admin)
        .json(category_draft())
        .await
        .assert_redirect_to("/admin/categories");

    let category = Category::find_or_fail(category.id).await?;
    assert_eq!(category.name, "Valheim Dedicated");
    assert_eq!(category.content_before.as_deref(), Some("<p>Draft intro</p>"));
    assert!(category.draft.is_none());
    assert!(category.draft_saved_at.is_none());

    Ok(())
}

#[laravel::test]
async fn discarding_a_category_draft_keeps_the_published_fields(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = category().await?;
    app.put(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&admin)
        .json(category_draft())
        .await
        .assert_ok();

    app.delete(format!("/admin/categories/{}/draft", category.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    let category = Category::find_or_fail(category.id).await?;
    assert!(category.draft.is_none());
    assert!(category.draft_saved_at.is_none());
    assert_eq!(category.name, "Valheim");

    Ok(())
}

async fn product() -> laravel::Result<Product> {
    let category = create!(Category::factory() { slug: "minecraft" }).await?;

    create!(Product::factory() {
        category: &category,
        name: "Stone",
        slug: "stone",
        price_per_month: Credits::from_credits(4),
    })
    .await
}

fn product_draft(product: &Product, addon: &Addon) -> serde_json::Value {
    json!({
        "category_id": product.category_id,
        "game_template_id": product.game_template_id,
        "name": "Stone Plus",
        "slug": "stone",
        "short_description": "Now with more memory",
        "badge": "New",
        "is_visible": true,
        "is_featured": false,
        "stock": null,
        "sort_order": 0,
        "memory_mb": 4096,
        "cpu_percent": 100,
        "disk_mb": 10240,
        "swap_mb": 0,
        "port_limit": 1,
        "backup_limit": 1,
        "database_limit": null,
        "price_per_month": "6.5",
        "setup_fee": "0",
        "addons": [{ "addon_id": addon.id, "display": "toggle", "max_quantity": null, "price_per_month": "1" }],
    })
}

#[laravel::test]
async fn product_drafts_are_previewed_only_by_admins(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let product = product().await?;
    let addon = Addon::factory().create().await?;

    app.put(format!("/admin/products/{}/draft", product.id))
        .acting_as(&admin)
        .json(product_draft(&product, &addon))
        .await
        .assert_ok();

    let saved = Product::find_or_fail(product.id).await?;
    assert_eq!(saved.name, "Stone");
    assert_eq!(saved.price_per_month, Credits::from_credits(4));
    assert_eq!(saved.draft.unwrap().price_per_month.as_deref(), Some("6.5"));

    app.get("/store/minecraft/stone?preview=1")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("product.name", "Stone")
        .equals("product.memory_mb", 2048)
        .equals("product.addons", json!([]))
        .equals("draft_preview", json!(null));

    app.get(format!("/admin/products/{}/draft", product.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Store/Product")
        .equals("product.name", "Stone Plus")
        .equals("product.memory_mb", 4096)
        .equals("product.price_per_month", 6_500)
        .equals("product.addons.0.id", addon.id)
        .equals("product.addons.0.price_per_month", 1_000)
        .equals("draft_preview.edit_url", format!("/admin/products/{}/edit", product.id));

    Ok(())
}

#[laravel::test]
async fn product_draft_previews_show_the_drafted_option_terms(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let product = product().await?;
    let addon = Addon::factory().create().await?;
    let software = create!(ProductOption::factory() { product: &product, env_key: "TYPE" }).await?;
    create!(ProductOptionValue::factory() { product_option: &software, label: "Vanilla", value: "VANILLA", is_default: true })
        .await?;
    create!(ProductOptionValue::factory() { product_option: &software, label: "Forge", value: "FORGE", sort_order: 1 })
        .await?;
    let mut draft = product_draft(&product, &addon);
    draft["options"] = json!([{
        "env_key": "TYPE",
        "is_offered": true,
        "default": "FORGE",
        "choices": [
            { "value": "VANILLA", "is_offered": false, "price_per_month": null },
            { "value": "FORGE", "is_offered": true, "price_per_month": "2" },
        ],
    }]);

    app.put(format!("/admin/products/{}/draft", product.id))
        .acting_as(&admin)
        .json(draft)
        .await
        .assert_ok();

    app.get("/store/minecraft/stone")
        .await
        .assert_inertia()
        .has_count("product.options.0.values", 2);

    app.get(format!("/admin/products/{}/draft", product.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("product.options.0.values", 1)
        .equals("product.options.0.values.0.label", "Forge")
        .equals("product.options.0.values.0.price_per_month", 2_000)
        .equals("quote.monthly", 6_500 + 2_000);

    Ok(())
}

#[laravel::test]
async fn saving_a_product_publishes_and_clears_its_draft(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let product = product().await?;
    let addon = Addon::factory().create().await?;
    let draft = product_draft(&product, &addon);
    app.put(format!("/admin/products/{}/draft", product.id))
        .acting_as(&admin)
        .json(draft.clone())
        .await
        .assert_ok();

    app.put(format!("/admin/products/{}", product.id))
        .acting_as(&admin)
        .json(draft)
        .await
        .assert_redirect();

    let product = Product::find_or_fail(product.id).await?;
    assert_eq!(product.name, "Stone Plus");
    assert_eq!(product.price_per_month, Credits::from_units(6_500));
    assert!(product.draft.is_none());

    app.delete(format!("/admin/products/{}/draft", product.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn discarding_a_product_draft_keeps_the_published_fields(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let product = product().await?;
    let addon = Addon::factory().create().await?;
    app.put(format!("/admin/products/{}/draft", product.id))
        .acting_as(&admin)
        .json(product_draft(&product, &addon))
        .await
        .assert_ok();

    app.delete(format!("/admin/products/{}/draft", product.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    let product = Product::find_or_fail(product.id).await?;
    assert!(product.draft.is_none());
    assert_eq!(product.name, "Stone");

    Ok(())
}
