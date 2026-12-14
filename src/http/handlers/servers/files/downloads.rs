use laravel::http::Download;
use laravel::prelude::*;
use tokio_util::io::ReaderStream;

use crate::http::handlers::servers::files::FilePath;
use crate::models::{Server, ServerPolicy, User};
use crate::runtime::files;

/// Streams one of the server's files to the browser.
pub async fn show(
    user: Authenticated<User>,
    server: Server,
    Query(file): Query<FilePath>,
) -> laravel::Result<Download> {
    user.authorize(ServerPolicy::view, &server).await?;

    let (contents, size) = files::download(&server, &file.path).await?;
    let name = files::normalized(&file.path)?
        .rsplit('/')
        .next()
        .unwrap_or("download")
        .to_owned();

    Ok(Download::try_stream(name, ReaderStream::new(contents)).with_header("content-length", size.to_string()))
}
