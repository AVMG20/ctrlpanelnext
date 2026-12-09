use laravel::head::Head;
use laravel::prelude::*;

use crate::http::handlers::servers::{self, backups, files, network, settings, startup};

pub fn routes(route: &mut Router) {
    route
        .get("/servers", servers::index)
        .with_head(Head::new().title("Servers"));

    route.prefix("/servers/{server}").group(|route| {
        route.get("/", servers::show);
        route.get("/files", files::index);
        route.get("/backups", backups::index);
        route.get("/network", network::show);
        route.get("/startup", startup::show);
        route.get("/settings", settings::show);
    });
}
