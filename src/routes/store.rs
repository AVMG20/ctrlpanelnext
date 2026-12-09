use laravel::prelude::*;

use crate::http::handlers::store::{self, categories, products};

pub fn routes(route: &mut Router) {
    route.get("/", store::index);
    route.get("/store/{category:slug}", categories::show);
    route.get("/store/{category:slug}/{product:slug}", products::show);
}
