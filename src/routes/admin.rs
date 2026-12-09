use laravel::head::Head;
use laravel::prelude::*;

use crate::http::handlers::admin::{
    addons, allocations, categories, dashboard, game_templates, products, servers, settings, users,
};

/// Routes under `/admin`, already behind `Authenticate` and `ensure_admin`.
pub fn routes(route: &mut Router) {
    route
        .with_head(Head::new().title_template("%s · Admin"))
        .group(|route| {
            route.get("/", dashboard::show).with_head(Head::new().title("Overview"));
            route.get("/users", users::index).with_head(Head::new().title("Users"));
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
        });
}
