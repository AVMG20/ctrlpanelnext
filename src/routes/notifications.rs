use laravel::head::Head;
use laravel::prelude::*;

use crate::http::handlers::notifications::{self, reads};

pub fn routes(route: &mut Router) {
    route
        .get("/notifications", notifications::index)
        .with_head(Head::new().title("Notifications"));
    route.post("/notifications/reads", reads::store);
    route.patch("/notifications/{notification}", notifications::update);
}
