use app::billing::Credits;
use app::models::{
    Addon, AddonDisplay, AddonOffer, AddonResource, Category, ChoiceTerms, GameTemplate, OptionKind, OptionTerms,
    OrderOption, Product, ProductOption, Server, TemplateVariable, User, VariableChoice,
};
use laravel::db::Json;
use laravel::http::client::Attachment;
use laravel::model::{create, joined};
use laravel::storage;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().create().await
}

/// A template with a required order option (`TYPE`), an optional one (`MODS`), and a variable
/// customers set in the panel (`MOTD`).
async fn template() -> laravel::Result<GameTemplate> {
    create!(GameTemplate::factory() {
        variables: Json(vec![
            order_option("TYPE", "Server software", "VANILLA", &["VANILLA", "PAPER", "FORGE"], true, OptionKind::Radio),
            order_option("MODS", "Mod support", "false", &["false", "true"], false, OptionKind::Toggle),
            TemplateVariable {
                key: "MOTD".into(),
                label: "Message of the day".into(),
                user_editable: true,
                ..TemplateVariable::default()
            },
        ]),
    })
    .await
}

fn order_option(
    key: &str,
    label: &str,
    default: &str,
    choices: &[&str],
    required: bool,
    display: OptionKind,
) -> TemplateVariable {
    TemplateVariable {
        key: key.into(),
        label: label.into(),
        default: default.into(),
        choices: choices
            .iter()
            .map(|value| VariableChoice {
                value: (*value).into(),
                label: value.to_lowercase(),
            })
            .collect(),
        order_option: Some(OrderOption {
            required,
            display,
            label: None,
            hint: Some(format!("Pick the {}.", label.to_lowercase())),
        }),
        ..TemplateVariable::default()
    }
}

/// An option as `(env_key, offered, [(value, sold, surcharge units, default)])`.
type Terms = (String, bool, Vec<(String, bool, i64, bool)>);

async fn option_terms(product: &Product) -> laravel::Result<Vec<Terms>> {
    Ok(ProductOption::for_product(product)
        .await?
        .iter()
        .map(|option| {
            (
                option.env_key.clone(),
                option.is_offered,
                option
                    .values
                    .iter()
                    .map(|value| {
                        (
                            value.value.clone(),
                            value.is_offered,
                            value.price_per_month.units(),
                            value.is_default,
                        )
                    })
                    .collect(),
            )
        })
        .collect())
}

fn terms(key: &str, choices: &[(&str, bool, i64, bool)]) -> Terms {
    (
        key.into(),
        true,
        choices
            .iter()
            .map(|(value, sold, price, default)| ((*value).into(), *sold, *price, *default))
            .collect(),
    )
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
        .equals("choices.game_templates.0.order_options.0.key", "TYPE")
        .equals("choices.game_templates.0.order_options.0.required", true)
        .has_count("choices.game_templates.0.order_options", 2);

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
async fn new_products_inherit_their_templates_order_options(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = Category::factory().create().await?;
    let template = template().await?;

    app.post("/admin/products")
        .acting_as(&admin)
        .json(product_input(&category, &template))
        .await
        .assert_redirect();

    let product = Product::first_where(Product::slug.eq("stone")).await?.unwrap();
    let mut mods = terms("MODS", &[("false", true, 0, true), ("true", true, 0, false)]);
    mods.1 = false;
    assert_eq!(
        option_terms(&product).await?,
        [
            terms(
                "TYPE",
                &[
                    ("VANILLA", true, 0, true),
                    ("PAPER", true, 0, false),
                    ("FORGE", true, 0, false)
                ]
            ),
            mods,
        ]
    );

    let software = ProductOption::first_where(ProductOption::env_key.eq("TYPE"))
        .await?
        .unwrap();
    assert_eq!(software.name, "Server software");
    assert_eq!(software.description.as_deref(), Some("Pick the server software."));
    assert_eq!(software.kind, OptionKind::Radio);
    assert!(software.is_required);

    app.get(format!("/admin/products/{}/edit", product.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("product.options.0.env_key", "TYPE")
        .equals("product.options.0.default", "VANILLA")
        .equals("product.options.1.is_offered", false);

    Ok(())
}

#[laravel::test]
async fn products_choose_the_choices_they_sell_and_their_surcharges(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = Category::factory().create().await?;
    let template = template().await?;
    let mut input = product_input(&category, &template);
    input["options"] = json!([
        {
            "env_key": "TYPE",
            "is_offered": true,
            "default": "FORGE",
            "choices": [
                { "value": "VANILLA", "is_offered": true, "price_per_month": null },
                { "value": "PAPER", "is_offered": false, "price_per_month": "3" },
                { "value": "FORGE", "is_offered": true, "price_per_month": "1.5" },
            ],
        },
        {
            "env_key": "MODS",
            "is_offered": true,
            "default": null,
            "choices": [
                { "value": "false", "is_offered": true },
                { "value": "true", "is_offered": true, "price_per_month": "0.5" },
            ],
        },
    ]);

    app.post("/admin/products")
        .acting_as(&admin)
        .json(input)
        .await
        .assert_redirect();

    let product = Product::first_where(Product::slug.eq("stone")).await?.unwrap();
    assert_eq!(
        option_terms(&product).await?,
        [
            terms(
                "TYPE",
                &[
                    ("VANILLA", true, 0, false),
                    ("PAPER", false, 3_000, false),
                    ("FORGE", true, 1_500, true)
                ]
            ),
            terms("MODS", &[("false", true, 0, true), ("true", true, 500, false)]),
        ]
    );

    let category = Category::find_or_fail(product.category_id).await?;
    let page = app.get(format!("/store/{}/{}", category.slug, product.slug)).await;
    page.assert_inertia()
        .has_count("product.options", 2)
        .has_count("product.options.0.values", 2)
        .equals("product.options.0.values.1.label", "forge")
        .equals("product.options.1.type", "toggle")
        .equals("quote.monthly", 4_500 + 1_500);

    Ok(())
}

#[laravel::test]
async fn required_options_are_always_offered(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let template = template().await?;
    let product = create!(Product::factory() { game_template: &template }).await?;
    let category = Category::find_or_fail(product.category_id).await?;
    let mut input = product_input(&category, &template);
    input["slug"] = json!(product.slug);
    input["options"] = json!([{
        "env_key": "TYPE",
        "is_offered": false,
        "default": "VANILLA",
        "choices": [{ "value": "VANILLA", "is_offered": true }],
    }]);

    app.put(format!("/admin/products/{}", product.id))
        .acting_as(&admin)
        .json(input)
        .await
        .assert_redirect();

    assert_eq!(
        option_terms(&product).await?[0],
        terms(
            "TYPE",
            &[
                ("VANILLA", true, 0, true),
                ("PAPER", false, 0, false),
                ("FORGE", false, 0, false)
            ]
        )
    );

    Ok(())
}

#[laravel::test]
async fn option_terms_must_fit_the_template(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = Category::factory().create().await?;
    let template = template().await?;
    let cases = [
        (
            json!({ "env_key": "MOTD", "is_offered": true, "choices": [] }),
            "options.0.env_key",
        ),
        (
            json!({ "env_key": "TYPE", "is_offered": true, "choices": [{ "value": "BUKKIT", "is_offered": true }] }),
            "options.0.choices.0.value",
        ),
        (
            json!({ "env_key": "TYPE", "is_offered": true, "choices": [{ "value": "PAPER", "is_offered": false }] }),
            "options.0.choices",
        ),
        (
            json!({
                "env_key": "TYPE",
                "is_offered": true,
                "default": "VANILLA",
                "choices": [{ "value": "PAPER", "is_offered": true }],
            }),
            "options.0.default",
        ),
        (
            json!({ "env_key": "TYPE", "choices": [{ "value": "PAPER", "is_offered": true, "price_per_month": "0.0005" }] }),
            "options.0.choices.0.price_per_month",
        ),
    ];

    for (terms, field) in cases {
        let mut input = product_input(&category, &template);
        input["options"] = json!([terms]);

        app.post("/admin/products")
            .acting_as(&admin)
            .json(input)
            .await
            .assert_invalid(&[field]);
    }

    assert_eq!(Product::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn changing_the_template_replaces_the_options(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let template = template().await?;
    let palworld = create!(GameTemplate::factory() {
        variables: Json(vec![order_option(
            "DIFFICULTY",
            "Difficulty",
            "normal",
            &["normal", "hard"],
            true,
            OptionKind::Select,
        )]),
    })
    .await?;
    let product = create!(Product::factory() { game_template: &template }).await?;
    ProductOption::sync(&product, &template, &[]).await?;
    let category = Category::find_or_fail(product.category_id).await?;
    let mut input = product_input(&category, &palworld);
    input["slug"] = json!(product.slug);

    app.put(format!("/admin/products/{}", product.id))
        .acting_as(&admin)
        .json(input)
        .await
        .assert_redirect();

    assert_eq!(
        option_terms(&product).await?,
        [terms(
            "DIFFICULTY",
            &[("normal", true, 0, true), ("hard", true, 0, false)]
        )]
    );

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
async fn the_product_list_shows_each_plans_resources_and_category(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let category = create!(Category::factory() { name: "Minecraft", slug: "minecraft" }).await?;
    create!(Product::factory() { category: &category, name: "Stone" }).await?;

    app.get("/admin/products")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Products/Index")
        .equals("products.0.name", "Stone")
        .equals("products.0.category", "Minecraft")
        .equals("products.0.category_slug", "minecraft")
        .equals("products.0.memory_mb", 2048)
        .equals("products.0.cpu_percent", 100)
        .equals("products.0.disk_mb", 10240)
        .equals("products.0.price_per_month", 5000)
        .equals("products.0.price_per_month_formatted", "5");

    Ok(())
}

#[laravel::test]
async fn the_game_template_list_counts_the_products_using_each(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let template = template().await?;
    create!(Product::factory() { game_template: &template }).await?;

    app.get("/admin/game-templates")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/GameTemplates/Index")
        .has_count("game_templates", 1)
        .equals("game_templates.0.id", template.id)
        .equals("game_templates.0.docker_image", template.docker_image.as_str())
        .equals("game_templates.0.protocol", "tcp")
        .equals("game_templates.0.products_count", 1)
        .missing("game_templates.0.variables");

    Ok(())
}

#[laravel::test]
async fn admins_copy_a_product_with_its_options_and_addons(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let template = template().await?;
    let product = create!(Product::factory() {
        game_template: &template,
        name: "Stone",
        slug: "stone",
        is_featured: true,
        draft_saved_at: laravel::now(),
    })
    .await?;
    ProductOption::sync(
        &product,
        &template,
        &[OptionTerms {
            env_key: "TYPE".into(),
            default: Some("FORGE".into()),
            choices: vec![
                ChoiceTerms {
                    value: "PAPER".into(),
                    is_offered: Some(false),
                    ..ChoiceTerms::default()
                },
                ChoiceTerms {
                    value: "FORGE".into(),
                    price_per_month: Some(Credits::from_credits(1)),
                    ..ChoiceTerms::default()
                },
            ],
            ..OptionTerms::default()
        }],
    )
    .await?;
    let backups = Addon::factory().create().await?;
    product
        .addons()
        .attach((
            &backups,
            joined!(AddonOffer {
                display: AddonDisplay::Quantity,
                max_quantity: Some(3),
                price_per_month: Some(Credits::from_credits(2)),
            }),
        ))
        .await?;
    create!(Product::factory() { slug: "stone-copy" }).await?;

    app.post(format!("/admin/products/{}/copies", product.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    let copy = Product::first_where(Product::slug.eq("stone-copy-2")).await?.unwrap();
    assert_eq!(copy.name, "Stone (copy)");
    assert!(!copy.is_visible);
    assert!(!copy.is_featured);
    assert_eq!(copy.category_id, product.category_id);
    assert_eq!(copy.limits, product.limits);
    assert_eq!(copy.price_per_month, product.price_per_month);
    assert_eq!(copy.draft, None);
    assert_eq!(copy.draft_saved_at, None);

    assert_eq!(option_terms(&copy).await?, option_terms(&product).await?);
    assert_eq!(
        option_terms(&copy).await?[0],
        terms(
            "TYPE",
            &[
                ("VANILLA", true, 0, false),
                ("PAPER", false, 0, false),
                ("FORGE", true, 1_000, true)
            ]
        )
    );

    app.assert_database_has(
        "addon_product",
        json!({ "addon_id": backups.id, "product_id": copy.id, "display": "quantity", "max_quantity": 3, "price_per_month": 2000 }),
    )
    .await;
    assert_eq!(
        ProductOption::query()
            .filter(ProductOption::product_id.eq(product.id))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn customers_cannot_change_the_catalog(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let product = Product::factory().create().await?;
    let addon = Addon::factory().create().await?;

    let attempts = [
        app.post("/admin/categories"),
        app.put(format!("/admin/categories/{}", product.category_id)),
        app.delete(format!("/admin/categories/{}", product.category_id)),
        app.put("/admin/category-order"),
        app.post("/admin/products"),
        app.put(format!("/admin/products/{}", product.id)),
        app.delete(format!("/admin/products/{}", product.id)),
        app.post(format!("/admin/products/{}/copies", product.id)),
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
