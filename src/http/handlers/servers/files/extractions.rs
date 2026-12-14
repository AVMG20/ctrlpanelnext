use laravel::prelude::*;

use crate::models::{Server, ServerPolicy};
use crate::runtime::files;

/// Unpacks an archive into a folder, by default the one it's in.
#[laravel::input]
#[validate(authorize(ServerPolicy::update, route("server")))]
pub struct Extraction {
    #[validate(required, max_length(4096))]
    pub path: String,
    pub destination: Option<String>,
}

pub async fn store(server: Server, Valid(input): Valid<Extraction>) -> laravel::Result<StatusCode> {
    let destination = match input.destination {
        Some(destination) => destination,
        None => parent(&input.path),
    };

    files::extract(&server, &input.path, &destination).await?;

    Ok(StatusCode::NO_CONTENT)
}

fn parent(path: &str) -> String {
    path.trim_end_matches('/')
        .rsplit_once('/')
        .map(|(parent, _)| parent.to_owned())
        .unwrap_or_default()
}
