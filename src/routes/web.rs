use laravel::auth::Authenticate;
use laravel::head::{Head, Robots};
use laravel::prelude::*;

use crate::http::middleware::ensure_admin;
use crate::routes;

/// Each area of the app registers its routes from its own file, so features can grow without
/// touching each other's routes.
pub fn routes(route: &mut Router) {
    routes::store::routes(route);
    routes::auth::routes(route);

    route.middleware(Authenticate).group(|route| {
        routes::dashboard::routes(route);
        routes::servers::routes(route);
        routes::billing::routes(route);
        routes::notifications::routes(route);
        routes::checkout::routes(route);
    });

    route
        .prefix("/admin")
        .middleware((Authenticate, ensure_admin))
        .with_head(Head::new().robots(Robots::None))
        .group(routes::admin::routes);

    route.fallback(async || laravel::abort(404));
}
