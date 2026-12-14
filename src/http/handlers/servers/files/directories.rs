use laravel::prelude::*;

use crate::models::{Server, ServerPolicy};
use crate::runtime::files;

#[laravel::input]
#[validate(authorize(ServerPolicy::update, route("server")))]
pub struct NewDirectory {
    #[validate(required, max_length(4096))]
    pub path: String,
}

pub async fn store(server: Server, Valid(input): Valid<NewDirectory>) -> laravel::Result<StatusCode> {
    files::create_directory(&server, &input.path).await?;

    Ok(StatusCode::CREATED)
}
