use laravel::head::Head;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::checkout;

pub fn routes(route: &mut Router) {
    route
        .get("/checkout/{product:slug}", checkout::show)
        .with_head(Head::new().title("Checkout"));
    route
        .post("/checkout/{product:slug}", checkout::store)
        .middleware(Throttle::per_minute(10).bucket("checkout"));
}
