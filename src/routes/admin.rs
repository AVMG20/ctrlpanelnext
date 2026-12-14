use laravel::head::Head;
use laravel::prelude::*;
use laravel::routing::{Action, resource};

use crate::http::handlers::admin::{
    addons, allocations, billing_settings, branding, categories, category_drafts, category_order, credit_adjustments,
    dashboard, game_template_exports, game_template_imports, game_template_previews, game_templates, product_copies,
    product_drafts, products, servers, settings, store_content, users,
};

/// Routes under `/admin`, already behind `Authenticate` and `ensure_admin`.
pub fn routes(route: &mut Router) {
    route
        .with_head(Head::new().title_template("%s · Admin"))
        .group(|route| {
            route.get("/", dashboard::show).with_head(Head::new().title("Overview"));
            route.get("/users", users::index).with_head(Head::new().title("Users"));
            route
                .get("/users/{user}", users::show)
                .with_head(Head::new().title("User"));
            route.put("/users/{user}", users::update);
            route.post("/users/{user}/credit-adjustments", credit_adjustments::store);
            route.put("/category-order", category_order::update);
            resource!(categories)
                .except([Action::Show])
                .with_head(Head::new().title("Categories"));
            route.get("/categories/{category}/draft", category_drafts::show);
            route.put("/categories/{category}/draft", category_drafts::update);
            route.delete("/categories/{category}/draft", category_drafts::destroy);
            resource!(products)
                .except([Action::Show])
                .with_head(Head::new().title("Products"));
            route.post("/products/{product}/copies", product_copies::store);
            route.get("/products/{product}/draft", product_drafts::show);
            route.put("/products/{product}/draft", product_drafts::update);
            route.delete("/products/{product}/draft", product_drafts::destroy);
            resource!(addons)
                .except([Action::Show])
                .with_head(Head::new().title("Addons"));
            resource!(game_templates)
                .except([Action::Show])
                .with_head(Head::new().title("Game templates"));
            route.get("/game-templates/{game_template}/export", game_template_exports::show);
            route.post("/game-template-previews", game_template_previews::store);
            route.post("/game-template-imports", game_template_imports::store);
            route
                .get("/servers", servers::index)
                .with_head(Head::new().title("Servers"));
            resource!(allocations::{index, store, destroy}).with_head(Head::new().title("Allocations"));
            route.put("/allocations/network", allocations::network::update);
            route
                .get("/settings", settings::index)
                .with_head(Head::new().title("Settings"));
            route
                .get("/settings/billing", billing_settings::edit)
                .with_head(Head::new().title("Billing settings"));
            route.put("/settings/billing", billing_settings::update);
            route
                .get("/settings/branding", branding::edit)
                .with_head(Head::new().title("Branding"));
            route.put("/settings/branding", branding::update);
            route
                .get("/settings/store", store_content::edit)
                .with_head(Head::new().title("Store content"));
            route.put("/settings/store", store_content::update);
        });
}
