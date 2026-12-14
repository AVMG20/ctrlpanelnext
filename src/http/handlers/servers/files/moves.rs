use laravel::prelude::*;

use crate::models::{Server, ServerPolicy};
use crate::runtime::files;

/// Renames a file or folder, or moves it to another folder of the server.
#[laravel::input]
#[validate(authorize(ServerPolicy::update, route("server")))]
pub struct Move {
    #[validate(required, max_length(4096))]
    pub from: String,
    #[validate(required, max_length(4096))]
    pub to: String,
}

pub async fn store(server: Server, Valid(input): Valid<Move>) -> laravel::Result<StatusCode> {
    files::rename(&server, &input.from, &input.to).await?;

    Ok(StatusCode::NO_CONTENT)
}
