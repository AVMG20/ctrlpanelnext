use laravel::head::Head;
use laravel::prelude::*;

use crate::http::handlers::admin::{
    addons, allocations, billing_settings, categories, credit_adjustments, dashboard, game_templates, products,
    servers, settings, users,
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
            route
                .get("/categories", categories::index)
                .with_head(Head::new().title("Categories"));
            route
                .get("/products", products::index)
                .with_head(Head::new().title("Products"));
            route
                .get("/addons", addons::index)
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
        });
}
