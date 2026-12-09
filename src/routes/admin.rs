use laravel::head::Head;
use laravel::prelude::*;

use laravel::routing::{Action, resource};

use crate::http::handlers::admin::{
    addons, allocations, billing_settings, branding, categories, category_order, credit_adjustments, dashboard,
    game_templates, product_option_values, product_options, products, servers, settings, store_content, users,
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
            resource!(products)
                .except([Action::Show])
                .with_head(Head::new().title("Products"));
            route.post("/products/{product}/options", product_options::store);
            route.put("/product-options/{product_option}", product_options::update);
            route.delete("/product-options/{product_option}", product_options::destroy);
            route.post("/product-options/{product_option}/values", product_option_values::store);
            route.put(
                "/product-option-values/{product_option_value}",
                product_option_values::update,
            );
            route.delete(
                "/product-option-values/{product_option_value}",
                product_option_values::destroy,
            );
            resource!(addons)
                .except([Action::Show])
                .with_head(Head::new().title("Addons"));
            route
                .get("/game-templates", game_templates::index)
                .with_head(Head::new().title("Game templates"));
            route
                .get("/servers", servers::index)
                .with_head(Head::new().title("Servers"));
            route
                .get("/allocations", allocations::index)
                .with_head(Head::new().title("Allocations"));
            route
                .get("/settings", settings::index)
                .with_head(Head::new().title("Settings"));
            route
                .get("/settings/billing", billing_settings::show)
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
