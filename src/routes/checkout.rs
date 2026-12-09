use laravel::head::Head;
use laravel::prelude::*;

use crate::http::handlers::checkout;

pub fn routes(route: &mut Router) {
    route
        .get("/checkout/{product:slug}", checkout::show)
        .with_head(Head::new().title("Checkout"));
}
