use app::billing::Credits;
use app::models::{
    Addon, AddonResource, Category, GameTemplate, OptionKind, Product, ProductOption, ProductOptionValue, Server,
    TemplateVariable, User,
};
use laravel::db::Json;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().create().await
}

async fn template() -> laravel::Result<GameTemplate> {
    create!(GameTemplate::factory() {
        variables: Json(vec![TemplateVariable {
            key: "TYPE".into(),
            label: "Server type".into(),
            description: None,
            default: "VANILLA".into(),
            user_editable: false,
            rules: None,
        }]),
    })
    .await
}

fn product_input(category: &Category, template: &GameTemplate) -> serde_json::Value {
    json!({
        "category_id": category.id,
        "game_template_id": template.id,
        "name": "Stone",
        "slug": "stone",
        "short_description": "A small world",
        "badge": "Popular",
        "is_visible": true,
        "is_featured": false,
        "stock": null,
        "sort_order": 0,
        "memory_mb": 2048,
        "cpu_percent": 100,
        "disk_mb": 10240,
        "swap_mb": 0,
        "port_limit": 1,
        "backup_limit": 2,
        "database_limit": null,
        "price_per_month": "4.5",
        "setup_fee": "0.125",
        "content_before": "<p onclick=\"steal()\">Hello</p><script>alert(1)</script>",
        "content_after": "<p></p>",
        "addons": [],
    })
}

#[laravel::test]
async fn admins_create_categories_with_sanitized_content(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.post("/admin/categories")
        .acting_as(&admin)
        .json(json!({
            "name": "Minecraft",
            "slug": "Minecraft",
            "description": "Blocks",
            "icon": "pickaxe",
            "is_visible": true,
            "content_before": "<h2 class=\"text-center\">Hi</h2><img src=\"x\" onerror=\"alert(1)\"><a href=\"javascript:alert(1)\">x</a>",
            "content_after": null,
        }))
        .await
        .assert_redirect_to("/admin/categories");

    let category = Category::first_where(Category::slug.eq("minecraft")).await?.unwrap();
    assert_eq!(
        category.content_before.as_deref(),
        Some("<h2 class=\"text-center\">Hi</h2><img><a rel=\"noopener noreferrer\">x</a>")
    );
    assert_eq!(category.content_after, None);

    Ok(())
}

#[laravel::test]
async fn category_slugs_must_be_unique_and_well_formed(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let taken = Category::factory().create().await?;
    let other = Category::factory().create().await?;

    app.post("/admin/categories")
        .acting_as(&admin)
        .json(json!({ "name": "Taken", "slug": taken.slug }))
        .await
        .assert_status(422)
        .assert_invalid(&["slug"]);

    app.post("/admin/categories")
        .acting_as(&admin)
        .json(json!({ "name": "Rust", "slug": "no spaces!" }))
        .await
        .assert_invalid(&["slug"]);

    app.put(format!("/admin/categories/{}", other.id))
        .acting_as(&admin)
        .json(json!({ "name": "Renamed", "slug": other.slug }))
        .await
        .assert_redirect_to("/admin/categories");

    assert_eq!(Category::find_or_fail(other.id).await?.name, "Renamed");

    Ok(())
}

#[laravel::test]
async fn category_images_are_stored_and_replaced(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = admin().await?;
    let category = Category::factory().create().await?;

    app.put(format!("/admin/categories/{}", category.id))
        .acting_as(&admin)
        .form([("name", "Minecraft"), ("slug", "minecraft"), ("is_visible", "1")])
        .attach("image", Attachment::fake_image("icon.png", 64, 64))
        .await
        .assert_redirect();

    let first = Category::find_or_fail(category.id).await?.image_path.unwrap();
    disk.assert_exists(&first).await;

    app.put(format!("/admin/categories/{}", category.id))
        .acting_as(&admin)
        .form([("name", "Minecraft"), ("slug", "minecraft"), ("is_visible", "1")])
        .attach("image", Attachment::fake_image("icon.png", 32, 32))
        .await
        .assert_redirect();

    let second = Category::find_or_fail(category.id).await?.image_path.unwrap();
    disk.assert_exists(&second).await;
    disk.assert_missing(&first).await;

    app.put(format!("/admin/categories/{}", category.id))
        .acting_as(&admin)
        .form([("name", "Minecraft"), ("slug", "minecraft"), ("remove_image", "1")])
        .await
        .assert_redirect();

    let category = Category::find_or_fail(category.id).await?;
    assert_eq!(category.image_path, None);
    assert!(!category.is_visible);
    disk.assert_missing(&second).await;

    app.put(format!("/admin/categories/{}", category.id))
        .acting_as(&admin)
        .form([("name", "Minecraft"), ("slug", "minecraft")])
        .attach("image", Attachment::fake("icon.png", 10))
        .await
        .assert_invalid(&["image"]);

    Ok(())
}

#[laravel::test]
async fn categories_with_products_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let product = Product::factory().create().await?;
    let empty = Category::factory().create().await?;

    app.delete(format!("/admin/categories/{}", product.category_id))
        .acting_as(&admin)
        .from("/admin/categories")
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Categories/Index")
        .has_flash("error");
    app.assert_database_has("categories", json!({ "id": product.category_id }))
        .await;

    app.delete(format!("/admin/categories/{}", empty.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/categories");
    app.assert_model_missing(&empty).await;

    Ok(())
}

#[laravel::test]
async fn categories_are_reordered(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let first = Category::factory().create().await?;
    let second = Category::factory().create().await?;

    app.put("/admin/category-order")
        .acting_as(&admin)
        .json(json!({ "ids": [second.id, first.id] }))
        .await
        .assert_redirect();

    assert_eq!(Category::find_or_fail(second.id).await?.sort_order, 0);
    assert_eq!(Category::find_or_fail(first.id).await?.sort_order, 1);

    Ok(())
}

#[laravel::test]
async fn admins_create_products_with_exact_prices(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = Category::factory().create().await?;
    let template = template().await?;
    let addon = Addon::factory().create().await?;
    let mut input = product_input(&category, &template);
    input["addons"] = json!([
        { "addon_id": addon.id, "display": "quantity", "max_quantity": 3, "price_per_month": "0.25" },
    ]);

    app.post("/admin/products")
        .acting_as(&admin)
        .json(input)
        .await
        .assert_redirect();

    let product = Product::first_where(Product::slug.eq("stone")).await?.unwrap();
    assert_eq!(product.price_per_month, Credits::from_units(4_500));
    assert_eq!(product.setup_fee, Credits::from_units(125));
    assert_eq!(product.limits.backup_limit, 2);
    assert_eq!(product.content_before.as_deref(), Some("<p>Hello</p>"));
    assert_eq!(product.content_after, None);
    app.assert_database_has(
        "addon_product",
        json!({
            "addon_id": addon.id,
            "product_id": product.id,
            "display": "quantity",
            "max_quantity": 3,
            "price_per_month": 250,
        }),
    )
    .await;

    app.get(format!("/admin/products/{}/edit", product.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Products/Form")
        .equals("product.price_per_month_formatted", "4.5")
        .equals(
            "product.addons",
            json!([{ "addon_id": addon.id, "display": "quantity", "max_quantity": 3, "price_per_month": "0.25" }]),
        )
        .equals("choices.game_templates.0.variables.0.key", "TYPE");

    Ok(())
}

#[laravel::test]
async fn products_set_how_each_addon_is_offered(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = Category::factory().create().await?;
    let template = template().await?;
    let product = create!(Product::factory() { category: &category, game_template: &template }).await?;
    let backups = Addon::factory().create().await?;
    let ports = create!(Addon::factory() { resource: AddonResource::Ports }).await?;
    let mut input = product_input(&category, &template);

    input["addons"] = json!([
        { "addon_id": backups.id, "display": "quantity", "max_quantity": 0, "price_per_month": "0.0001" },
        { "addon_id": 9999, "display": "spinner" },
    ]);
    app.put(format!("/admin/products/{}", product.id))
        .acting_as(&admin)
        .json(input.clone())
        .await
        .assert_invalid(&[
            "addons.0.max_quantity",
            "addons.0.price_per_month",
            "addons.1.addon_id",
            "addons.1.display",
        ]);

    input["addons"] = json!([
        { "addon_id": backups.id, "display": "quantity" },
        { "addon_id": backups.id, "display": "toggle" },
    ]);
    app.put(format!("/admin/products/{}", product.id))
        .acting_as(&admin)
        .json(input.clone())
        .await
        .assert_invalid(&["addons.1.addon_id"]);

    input["addons"] = json!([
        { "addon_id": backups.id, "display": "toggle", "max_quantity": 4 },
        { "addon_id": ports.id, "display": "quantity", "max_quantity": 2 },
    ]);
    app.put(format!("/admin/products/{}", product.id))
        .acting_as(&admin)
        .json(input)
        .await
        .assert_redirect();

    app.assert_database_has(
        "addon_product",
        json!({ "addon_id": backups.id, "product_id": product.id, "display": "toggle", "max_quantity": null }),
    )
    .await;
    app.assert_database_has(
        "addon_product",
        json!({ "addon_id": ports.id, "product_id": product.id, "display": "quantity", "max_quantity": 2 }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn product_prices_reject_fractions_of_a_unit(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = Category::factory().create().await?;
    let template = template().await?;
    let mut input = product_input(&category, &template);
    input["price_per_month"] = json!("1.2345");
    input["setup_fee"] = json!("-1");
    input["memory_mb"] = json!(0);

    app.post("/admin/products")
        .acting_as(&admin)
        .json(input)
        .await
        .assert_status(422)
        .assert_invalid(&["price_per_month", "setup_fee", "memory_mb"]);

    app.assert_database_empty("products").await;

    Ok(())
}

#[laravel::test]
async fn products_with_servers_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let product = Product::factory().create().await?;
    create!(Server::factory() { product_id: product.id }).await?;
    let unsold = Product::factory().create().await?;

    app.delete(format!("/admin/products/{}", product.id))
        .acting_as(&admin)
        .from("/admin/products")
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Products/Index")
        .has_flash("error");
    app.assert_model_exists(&product).await;

    app.delete(format!("/admin/products/{}", unsold.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/products");
    app.assert_model_missing(&unsold).await;

    Ok(())
}

#[laravel::test]
async fn options_must_set_one_of_the_templates_variables(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let template = template().await?;
    let product = create!(Product::factory() { game_template: &template }).await?;
    let option = json!({ "name": "Software", "kind": "radio", "env_key": "TYPE", "is_required": true });

    app.post(format!("/admin/products/{}/options", product.id))
        .acting_as(&admin)
        .from(&format!("/admin/products/{}/edit", product.id))
        .form([("name", "Software"), ("kind", "radio"), ("env_key", "MISSING")])
        .await
        .assert_invalid_in("option", &["env_key"]);

    app.post(format!("/admin/products/{}/options", product.id))
        .acting_as(&admin)
        .json(option.clone())
        .await
        .assert_redirect();

    app.post(format!("/admin/products/{}/options", product.id))
        .acting_as(&admin)
        .json(option)
        .await
        .assert_invalid(&["env_key"]);

    let created = ProductOption::first_where(ProductOption::product_id.eq(product.id))
        .await?
        .unwrap();
    assert_eq!(created.kind, app::models::OptionKind::Radio);

    app.put(format!("/admin/product-options/{}", created.id))
        .acting_as(&admin)
        .json(json!({ "name": "Loader", "kind": "select", "env_key": "TYPE", "is_required": false }))
        .await
        .assert_redirect();

    let updated = ProductOption::find_or_fail(created.id).await?;
    assert_eq!(updated.name, "Loader");
    assert!(!updated.is_required);

    app.delete(format!("/admin/product-options/{}", created.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.assert_model_missing(&updated).await;

    Ok(())
}

#[laravel::test]
async fn option_values_keep_a_single_default(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let option = ProductOption::factory().create().await?;
    let vanilla =
        create!(ProductOptionValue::factory() { product_option: &option, value: "VANILLA", is_default: true }).await?;

    app.post(format!("/admin/product-options/{}/values", option.id))
        .acting_as(&admin)
        .json(json!({ "label": "Forge", "value": "FORGE", "price_per_month": "1.5", "is_default": true }))
        .await
        .assert_redirect();

    let forge = ProductOptionValue::first_where(ProductOptionValue::value.eq("FORGE"))
        .await?
        .unwrap();
    assert_eq!(forge.price_per_month, Credits::from_units(1_500));
    assert!(forge.is_default);
    assert!(!ProductOptionValue::find_or_fail(vanilla.id).await?.is_default);

    app.post(format!("/admin/product-options/{}/values", option.id))
        .acting_as(&admin)
        .from("/admin/products")
        .form([("label", "Again"), ("value", "FORGE"), ("price_per_month", "0")])
        .await
        .assert_invalid_in("value", &["value"]);

    app.put(format!("/admin/product-option-values/{}", forge.id))
        .acting_as(&admin)
        .json(json!({ "label": "Forge 1.20", "value": "FORGE", "price_per_month": "2", "is_default": false }))
        .await
        .assert_redirect();

    let forge = ProductOptionValue::find_or_fail(forge.id).await?;
    assert_eq!(forge.label, "Forge 1.20");
    assert_eq!(forge.price_per_month, Credits::from_credits(2));

    app.delete(format!("/admin/product-option-values/{}", forge.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.assert_model_missing(&forge).await;

    Ok(())
}

#[laravel::test]
async fn a_toggle_option_has_an_off_and_an_on_value(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let template = template().await?;
    let product = create!(Product::factory() { game_template: &template }).await?;
    let option =
        create!(ProductOption::factory() { product: &product, env_key: "TYPE", kind: OptionKind::Toggle }).await?;
    create!(ProductOptionValue::factory() { product_option: &option, value: "false" }).await?;
    create!(ProductOptionValue::factory() { product_option: &option, value: "true" }).await?;

    app.post(format!("/admin/product-options/{}/values", option.id))
        .acting_as(&admin)
        .json(json!({ "label": "Maybe", "value": "maybe", "price_per_month": "0" }))
        .await
        .assert_invalid(&["value"]);

    let other = create!(Product::factory() { game_template: &template }).await?;
    let cards = create!(ProductOption::factory() { product: &other, env_key: "TYPE" }).await?;
    for value in ["a", "b", "c"] {
        create!(ProductOptionValue::factory() { product_option: &cards, value }).await?;
    }

    app.put(format!("/admin/product-options/{}", cards.id))
        .acting_as(&admin)
        .json(json!({ "name": "Software", "kind": "toggle", "env_key": "TYPE" }))
        .await
        .assert_invalid(&["kind"]);

    Ok(())
}

#[laravel::test]
async fn categories_may_use_bundled_icons(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = Category::factory().create().await?;

    app.put(format!("/admin/categories/{}", category.id))
        .acting_as(&admin)
        .json(json!({ "name": "Minecraft", "slug": "minecraft", "icon": "/images/games/minecraft-icon.webp" }))
        .await
        .assert_redirect();
    assert_eq!(
        Category::find_or_fail(category.id).await?.icon.as_deref(),
        Some("/images/games/minecraft-icon.webp")
    );

    app.put(format!("/admin/categories/{}", category.id))
        .acting_as(&admin)
        .json(json!({ "name": "Minecraft", "slug": "minecraft", "icon": "javascript:alert(1)" }))
        .await
        .assert_invalid(&["icon"]);

    Ok(())
}

#[laravel::test]
async fn admins_manage_addons(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let product = Product::factory().create().await?;
    let input = json!({
        "name": "Extra backups",
        "slug": "extra-backups",
        "description": "Two more backups",
        "resource": "backups",
        "amount": 2,
        "price_per_month": "2.25",
        "max_quantity": 4,
        "is_active": true,
        "product_ids": [product.id],
    });

    app.post("/admin/addons")
        .acting_as(&admin)
        .json(input.clone())
        .await
        .assert_redirect_to("/admin/addons");

    let addon = Addon::first_where(Addon::slug.eq("extra-backups")).await?.unwrap();
    assert_eq!(addon.resource, AddonResource::Backups);
    assert_eq!(addon.price_per_month, Credits::from_units(2_250));
    app.assert_database_has(
        "addon_product",
        json!({ "addon_id": addon.id, "product_id": product.id }),
    )
    .await;

    app.post("/admin/addons")
        .acting_as(&admin)
        .json(input.clone())
        .await
        .assert_invalid(&["slug"]);

    for resource in ["memory_mb", "disk_mb", "cpu_percent", "swap_mb"] {
        let mut removed = input.clone();
        removed["slug"] = json!(format!("extra-{resource}"));
        removed["resource"] = json!(resource);

        app.post("/admin/addons")
            .acting_as(&admin)
            .json(removed)
            .await
            .assert_invalid(&["resource"]);
    }

    app.post("/admin/addons")
        .acting_as(&admin)
        .json(json!({ "name": "X", "slug": "x", "resource": "gold", "amount": 0, "price_per_month": "1", "max_quantity": 0 }))
        .await
        .assert_invalid(&["resource", "amount", "max_quantity"]);

    app.put(format!("/admin/addons/{}", addon.id))
        .acting_as(&admin)
        .json(json!({
            "name": "Extra backups",
            "slug": "extra-backups",
            "resource": "backups",
            "amount": 3,
            "price_per_month": "3",
            "max_quantity": 2,
            "is_active": false,
            "product_ids": [],
        }))
        .await
        .assert_redirect_to("/admin/addons");

    let addon = Addon::find_or_fail(addon.id).await?;
    assert_eq!(addon.amount, 3);
    assert!(!addon.is_active);
    app.assert_database_empty("addon_product").await;

    app.get(format!("/admin/addons/{}/edit", addon.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Addons/Form")
        .equals("addon.price_per_month_formatted", "3");

    app.delete(format!("/admin/addons/{}", addon.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/addons");
    app.assert_model_missing(&addon).await;

    Ok(())
}

#[laravel::test]
async fn admin_catalog_pages_render(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let product = Product::factory().create().await?;
    let addon = Addon::factory().create().await?;

    for (path, component) in [
        ("/admin/categories/create".to_owned(), "Admin/Categories/Form"),
        (
            format!("/admin/categories/{}/edit", product.category_id),
            "Admin/Categories/Form",
        ),
        ("/admin/products/create".to_owned(), "Admin/Products/Form"),
        (format!("/admin/products/{}/edit", product.id), "Admin/Products/Form"),
        ("/admin/addons/create".to_owned(), "Admin/Addons/Form"),
        (format!("/admin/addons/{}/edit", addon.id), "Admin/Addons/Form"),
        ("/admin/settings/branding".to_owned(), "Admin/Settings/Branding"),
        ("/admin/settings/store".to_owned(), "Admin/Settings/Store"),
    ] {
        app.get(path)
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_inertia()
            .component(component);
    }

    Ok(())
}

#[laravel::test]
async fn customers_cannot_change_the_catalog(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let product = Product::factory().create().await?;
    let option = create!(ProductOption::factory() { product: &product }).await?;
    let value = create!(ProductOptionValue::factory() { product_option: &option }).await?;
    let addon = Addon::factory().create().await?;

    let attempts = [
        app.post("/admin/categories"),
        app.put(format!("/admin/categories/{}", product.category_id)),
        app.delete(format!("/admin/categories/{}", product.category_id)),
        app.put("/admin/category-order"),
        app.post("/admin/products"),
        app.put(format!("/admin/products/{}", product.id)),
        app.delete(format!("/admin/products/{}", product.id)),
        app.post(format!("/admin/products/{}/options", product.id)),
        app.put(format!("/admin/product-options/{}", option.id)),
        app.delete(format!("/admin/product-options/{}", option.id)),
        app.post(format!("/admin/product-options/{}/values", option.id)),
        app.put(format!("/admin/product-option-values/{}", value.id)),
        app.delete(format!("/admin/product-option-values/{}", value.id)),
        app.post("/admin/addons"),
        app.put(format!("/admin/addons/{}", addon.id)),
        app.delete(format!("/admin/addons/{}", addon.id)),
        app.put("/admin/settings/branding"),
        app.put("/admin/settings/store"),
    ];

    for attempt in attempts {
        attempt.acting_as(&customer).json(json!({})).await.assert_forbidden();
    }

    for path in [
        "/admin/categories/create",
        "/admin/settings/branding",
        "/admin/settings/store",
    ] {
        app.get(path).acting_as(&customer).await.assert_forbidden();
    }

    app.assert_model_exists(&product).await;
    app.assert_model_exists(&addon).await;

    Ok(())
}
