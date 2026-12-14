use laravel::http::UploadedFile;
use laravel::prelude::*;

use crate::models::{Server, ServerPolicy};
use crate::runtime::files;

/// The largest file one upload may send. The browser sends one file per request.
pub const MAX_BYTES: u64 = 512 * 1024 * 1024;

/// The largest upload form: one file plus room for the form's other fields.
pub const FORM_BYTES: usize = MAX_BYTES as usize + 1024 * 1024;

#[laravel::input]
#[validate(authorize(ServerPolicy::update, route("server")))]
pub struct Upload {
    #[validate(max_length(4096))]
    pub directory: Option<String>,
    #[validate(required, max_items(20))]
    pub files: Vec<UploadedFile>,
}

pub async fn store(server: Server, Valid(input): Valid<Upload>) -> laravel::Result<StatusCode> {
    for file in &input.files {
        let source = tokio::fs::File::open(file.path()).await?;

        files::upload(
            &server,
            input.directory.as_deref().unwrap_or_default(),
            file.client_name(),
            source,
            MAX_BYTES,
        )
        .await?;
    }

    Ok(StatusCode::CREATED)
}
