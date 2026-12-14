use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Server, ServerPolicy};
use crate::runtime::files;

/// Entries of one folder to pack into a new `.tar.gz` next to them.
#[laravel::input]
#[validate(authorize(ServerPolicy::update, route("server")))]
pub struct NewArchive {
    #[validate(max_length(4096))]
    pub directory: Option<String>,
    #[validate(required, max_items(500), each(required, max_length(255)))]
    pub names: Vec<String>,
}

#[derive(Serialize)]
pub struct Archive {
    pub path: String,
}

pub async fn store(server: Server, Valid(input): Valid<NewArchive>) -> laravel::Result<(StatusCode, Json<Archive>)> {
    let path = files::compress(&server, input.directory.as_deref().unwrap_or_default(), &input.names).await?;

    Ok((StatusCode::CREATED, Json(Archive { path })))
}
