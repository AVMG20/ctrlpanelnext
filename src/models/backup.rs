use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Server;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BackupStatus {
    #[default]
    Pending,
    Completed,
    Failed,
}

/// Where the latest restore from this backup got to. `None` until it's first restored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RestoreStatus {
    Restoring,
    Restored,
    Failed,
}

#[model(route_key = "uuid")]
pub struct Backup {
    pub id: u64,
    pub uuid: Uuid,
    pub server_id: u64,
    pub name: String,
    #[default]
    pub size_bytes: i64,
    #[default]
    pub status: BackupStatus,
    pub checksum: Option<String>,
    pub completed_at: Option<Timestamp>,
    /// Why making the backup failed.
    pub error: Option<String>,
    pub restore_status: Option<RestoreStatus>,
    /// Why the latest restore failed.
    pub restore_error: Option<String>,
    /// Whether the server was running when the restore began, so the restore starts it again.
    #[default]
    pub restart_after_restore: bool,
    pub restore_started_at: Option<Timestamp>,
    pub restore_finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub server: BelongsTo<Server>,
}

#[factory(Backup)]
pub struct BackupFactory;

impl BackupFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Backup> {
        create!(Backup {
            uuid: laravel::str::uuid(),
            server: Server::factory(),
            name: fake.words(2),
        })
    }
}
