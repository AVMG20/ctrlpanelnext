use app::models::{Allocation, Category, Product, Server, User};
use laravel::model::create;
use laravel::testing::prelude::*;

const CUSTOMER_PAGES: &[(&str, &str)] = &[
    ("/dashboard", "Dashboard"),
    ("/servers", "Servers/Index"),
    ("/billing", "Billing/Index"),
    ("/account", "Account/Show"),
];

const ADMIN_PAGES: &[(&str, &str)] = &[
    ("/admin", "Admin/Overview"),
    ("/admin/users", "Admin/Users/Index"),
    ("/admin/categories", "Admin/Categories/Index"),
    ("/admin/products", "Admin/Products/Index"),
    ("/admin/addons", "Admin/Addons/Index"),
    ("/admin/game-templates", "Admin/GameTemplates/Index"),
    ("/admin/servers", "Admin/Servers/Index"),
    ("/admin/allocations", "Admin/Allocations/Index"),
    ("/admin/settings", "Admin/Settings/Index"),
];

const SERVER_TABS: &[(&str, &str)] = &[
    ("", "Server/Console"),
    ("/files", "Server/Files"),
    ("/backups", "Server/Backups"),
    ("/network", "Server/Network"),
    ("/startup", "Server/Startup"),
    ("/settings", "Server/Settings"),
];

#[laravel::test]
async fn the_storefront_renders_for_guests(app: Application) -> laravel::Result<()> {
    let category = Category::factory().create().await?;
    let product = create!(Product::factory() { category: &category, is_featured: true }).await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Store/Index")
        .has_count("categories", 1)
        .equals("categories.0.products_count", 1)
        .equals("featured.0.slug", product.slug.as_str())
        .equals("auth.user", json!(null));

    app.get(format!("/store/{}", category.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Store/Category")
        .equals("products.0.slug", product.slug.as_str());

    app.get(format!("/store/{}/{}", category.slug, product.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Store/Product")
        .equals("product.slug", product.slug.as_str());

    Ok(())
}

#[laravel::test]
async fn hidden_categories_and_products_are_not_found(app: Application) -> laravel::Result<()> {
    let hidden = Category::factory().hidden().create().await?;
    let category = Category::factory().create().await?;
    let product = create!(Product::factory() { category: &category, is_visible: false }).await?;

    app.get(format!("/store/{}", hidden.slug)).await.assert_not_found();
    app.get(format!("/store/{}/{}", category.slug, product.slug))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn products_are_only_found_in_their_own_category(app: Application) -> laravel::Result<()> {
    let other = Category::factory().create().await?;
    let product = Product::factory().create().await?;

    app.get(format!("/store/{}/{}", other.slug, product.slug))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    for (path, _) in CUSTOMER_PAGES.iter().chain(ADMIN_PAGES) {
        app.get(path).await.assert_redirect_to("/login");
    }

    Ok(())
}

#[laravel::test]
async fn customers_see_their_dashboard_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for (path, component) in CUSTOMER_PAGES {
        app.get(path)
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .component(component);
    }

    Ok(())
}

#[laravel::test]
async fn shared_props_describe_the_user_without_secrets(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("auth.user.id", user.id)
        .equals("auth.user.is_admin", false)
        .equals("auth.user.balance", 0)
        .equals("auth.user.balance_formatted", "0")
        .missing("auth.user.password")
        .missing("auth.user.remember_token")
        .equals("notifications.unread_count", 0)
        .equals("branding.store_name", "CtrlPanel")
        .equals("branding.theme", "ember")
        .equals("branding.favicon_url", "/favicon.svg");

    Ok(())
}

#[laravel::test]
async fn customers_cannot_enter_the_admin_area(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for (path, _) in ADMIN_PAGES {
        app.get(path).acting_as(&user).await.assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn admins_see_the_admin_area(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    for (path, component) in ADMIN_PAGES {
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
async fn admins_see_servers_with_their_owners_and_allocations_with_their_servers(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = create!(User::factory() { name: "Alice Blocks", email: "alice@example.com" }).await?;
    let product = create!(Product::factory() { name: "Stone" }).await?;
    let server = create!(Server::factory() { user: &owner, product: &product, name: "Skyblock" }).await?;
    create!(Allocation::factory() { server: &server, port: 25565_u16, is_primary: true }).await?;
    create!(Allocation::factory() { port: 25566_u16 }).await?;

    app.get("/admin/servers")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Servers/Index")
        .has_count("servers", 1)
        .equals("servers.0.name", "Skyblock")
        .equals("servers.0.plan", "Stone")
        .equals("servers.0.owner.id", owner.id)
        .equals("servers.0.owner.email", "alice@example.com")
        .equals("servers.0.status", "installing")
        .equals("servers.0.price_per_month_formatted", "5")
        .missing("servers.0.environment");

    app.get("/admin/allocations")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Allocations/Index")
        .has_count("allocations", 2)
        .equals("allocations.0.ip", "127.0.0.1")
        .equals("allocations.0.port", 25565)
        .equals("allocations.0.is_primary", true)
        .equals("allocations.0.server.name", "Skyblock")
        .equals("allocations.1.server", json!(null));

    Ok(())
}

#[laravel::test]
async fn owners_see_every_tab_of_their_server(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let server = create!(Server::factory() { user: &user }).await?;

    app.get("/servers")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("servers.0.uuid", server.uuid.to_string());

    for (tab, component) in SERVER_TABS {
        app.get(format!("/servers/{}{tab}", server.uuid))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .component(component)
            .equals("server.uuid", server.uuid.to_string())
            .equals("server.status", "installing");
    }

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_find_a_server(app: Application) -> laravel::Result<()> {
    let server = Server::factory().create().await?;
    let stranger = User::factory().create().await?;

    for (tab, _) in SERVER_TABS {
        app.get(format!("/servers/{}{tab}", server.uuid))
            .acting_as(&stranger)
            .await
            .assert_not_found();
    }

    app.get(format!("/servers/{}", server.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn unknown_pages_render_the_error_page(app: Application) {
    app.get("/nowhere")
        .await
        .assert_not_found()
        .assert_inertia()
        .component("Error");
}
