use laravel::head::Head;
use laravel::prelude::*;

use crate::http::handlers::billing::{self, cancellations};

pub fn routes(route: &mut Router) {
    route
        .get("/billing", billing::index)
        .with_head(Head::new().title("Billing"));
    route.post("/billing/servers/{server}/cancellation", cancellations::store);
}
