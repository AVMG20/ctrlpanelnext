use laravel::http::Download;
use laravel::prelude::*;
use tokio_util::io::ReaderStream;

use crate::http::handlers::servers::backups;
use crate::models::{Backup, Server, User};
use crate::runtime::backups as runtime_backups;

pub async fn show(user: Authenticated<User>, server: Server, backup: Backup) -> laravel::Result<Download> {
    let backup = backups::owned(&user, &server, backup).await?;
    let (archive, size) = runtime_backups::download(&backup).await?;
    let name = format!("{}-{}.tar.gz", server.name.slug(), backup.name.slug());

    Ok(Download::try_stream(name, ReaderStream::new(archive)).with_header("content-length", size.to_string()))
}
