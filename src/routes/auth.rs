use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::head::Head;
use laravel::prelude::*;

use crate::http::handlers::auth::{new_passwords, password_reset_links, registrations, sessions};

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route
            .get("/login", sessions::create)
            .with_head(Head::new().title("Log in"));
        route.post("/login", sessions::store);
        route
            .get("/register", registrations::create)
            .with_head(Head::new().title("Create an account"));
        route.post("/register", registrations::store);
        route
            .get("/forgot-password", password_reset_links::create)
            .with_head(Head::new().title("Forgot password"));
        route.post("/forgot-password", password_reset_links::store);
        route
            .get("/reset-password/{token}", new_passwords::create)
            .with_head(Head::new().title("Reset password"));
        route.post("/reset-password", new_passwords::store);
    });

    route.post("/logout", sessions::destroy).middleware(Authenticate);
}
