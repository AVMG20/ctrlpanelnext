//! The server's backups. `restorations` restores one over the server's files and `downloads`
//! sends one's archive.

pub mod downloads;
pub mod restorations;

use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::http::handlers::servers;
use crate::models::{Backup, BackupStatus, RestoreStatus, Server, ServerPolicy, User};
use crate::runtime::backups;

#[laravel::input]
#[validate(authorize(ServerPolicy::update, route("server")))]
pub struct NewBackup {
    #[validate(max_length(100))]
    pub name: Option<String>,
    #[serde(default)]
    #[validate(max_items(50), each(max_length(255)))]
    pub ignored: Vec<String>,
}

pub async fn index(user: Authenticated<User>, server: Server) -> laravel::Result<Page> {
    let backups = backups::list(&server)
        .await?
        .iter()
        .map(BackupRow::from)
        .collect::<Vec<_>>();
    let backup_limit = server.limits.backup_limit;

    Ok(servers::render(&user, server, "Server/Backups")
        .await?
        .with("backups", backups)
        .with("backup_limit", backup_limit))
}

pub async fn store(server: Server, Valid(input): Valid<NewBackup>) -> laravel::Result<(StatusCode, Json<BackupRow>)> {
    let name = input
        .name
        .unwrap_or_else(|| format!("Backup {}", laravel::now().strftime("%Y-%m-%d %H:%M")));
    let backup = backups::create(&server, &name, input.ignored).await?;

    Ok((StatusCode::CREATED, Json(BackupRow::from(&backup))))
}

pub async fn destroy(user: Authenticated<User>, server: Server, backup: Backup) -> laravel::Result<StatusCode> {
    let backup = owned(&user, &server, backup).await?;

    backups::delete(backup).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// The backup, when it belongs to a server the user may change. Anyone else gets a `404`.
pub async fn owned(user: &User, server: &Server, backup: Backup) -> laravel::Result<Backup> {
    user.authorize(ServerPolicy::update, server).await?;

    laravel::abort_if(backup.server_id != server.id, 404)?;

    Ok(backup)
}

#[derive(Serialize)]
pub struct BackupRow {
    pub uuid: String,
    pub name: String,
    pub status: BackupStatus,
    pub size_bytes: i64,
    /// Why making the backup failed.
    pub error: Option<String>,
    pub created_at: Timestamp,
    pub completed_at: Option<Timestamp>,
    pub restore: Option<Restore>,
}

/// The latest restore from a backup.
#[derive(Serialize)]
pub struct Restore {
    pub status: RestoreStatus,
    pub error: Option<String>,
    pub restarts_server: bool,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
}

impl From<&Backup> for BackupRow {
    fn from(backup: &Backup) -> Self {
        Self {
            uuid: backup.uuid.to_string(),
            name: backup.name.clone(),
            status: backup.status,
            size_bytes: backup.size_bytes,
            error: backup.error.clone(),
            created_at: backup.created_at,
            completed_at: backup.completed_at,
            restore: backup.restore_status.map(|status| Restore {
                status,
                error: backup.restore_error.clone(),
                restarts_server: backup.restart_after_restore,
                started_at: backup.restore_started_at,
                finished_at: backup.restore_finished_at,
            }),
        }
    }
}
