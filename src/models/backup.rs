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
