use laravel::prelude::*;

use crate::http::handlers::servers::backups;
use crate::models::{Backup, Server, User};
use crate::runtime::backups as runtime_backups;

/// Queues restoring the backup. The job stops the server, verifies the checksum, and replaces
/// the server's files with the backup's.
pub async fn store(user: Authenticated<User>, server: Server, backup: Backup) -> laravel::Result<StatusCode> {
    let backup = backups::owned(&user, &server, backup).await?;

    runtime_backups::restore(&backup).await?;

    Ok(StatusCode::ACCEPTED)
}
