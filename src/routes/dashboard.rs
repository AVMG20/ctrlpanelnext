use laravel::head::Head;
use laravel::prelude::*;

use crate::http::handlers::{account, dashboard};

pub fn routes(route: &mut Router) {
    route
        .get("/dashboard", dashboard::show)
        .with_head(Head::new().title("Dashboard"));
    route
        .get("/account", account::show)
        .with_head(Head::new().title("Account"));
}
