use laravel::head::Head;
use laravel::http::middleware::{LimitBody, LimitUploads, Throttle, Timeout};
use laravel::prelude::*;

use crate::http::handlers::servers::{
    self, backups, commands, files, live, network, power, reinstalls, settings, startup,
};

pub fn routes(route: &mut Router) {
    route
        .get("/servers", servers::index)
        .with_head(Head::new().title("Servers"));

    route.prefix("/servers/{server}").group(|route| {
        route.get("/", servers::show);
        route.get("/files", files::index);
        route.get("/files/edit", files::edit);
        route.post("/files", files::store);
        route.put("/files", files::update).middleware(LimitBody::megabytes(5));
        route.delete("/files", files::destroy);
        route.post("/files/directories", files::directories::store);
        route.post("/files/moves", files::moves::store);
        route.post("/files/uploads", files::uploads::store).middleware((
            LimitUploads::bytes(files::uploads::FORM_BYTES),
            Timeout::after(15.minutes()),
        ));
        route.get("/files/downloads", files::downloads::show);
        route
            .post("/files/archives", files::archives::store)
            .middleware(Timeout::after(10.minutes()));
        route
            .post("/files/extractions", files::extractions::store)
            .middleware(Timeout::after(10.minutes()));
        route.get("/backups", backups::index);
        route
            .post("/backups", backups::store)
            .middleware(Throttle::per_minute(10).bucket("server-backups"));
        route.delete("/backups/{backup}", backups::destroy);
        route.post("/backups/{backup}/restorations", backups::restorations::store);
        route.get("/backups/{backup}/downloads", backups::downloads::show);
        route.get("/network", network::show);
        route.get("/startup", startup::show);
        route.put("/startup", startup::update);
        route.get("/settings", settings::show);
        route.put("/settings", settings::update);
        route
            .post("/reinstalls", reinstalls::store)
            .middleware(Throttle::per_minute(5).bucket("server-reinstalls"));
        route.get("/live", live::show);
        route
            .post("/commands", commands::store)
            .middleware(Throttle::per_minute(30).bucket("console-commands"));
        route
            .post("/power", power::store)
            .middleware(Throttle::per_minute(10).bucket("server-power"));
    });
}
