use laravel::inertia::Page;
use laravel::prelude::*;

use crate::http::handlers::servers;
use crate::models::{Server, User};

pub async fn show(user: Authenticated<User>, server: Server) -> laravel::Result<Page> {
    servers::render(&user, server, "Server/Settings").await
}
