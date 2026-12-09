use laravel::db;
use serde::{Deserialize, Serialize};

/// The resources a product grants and a server is limited to, stored as plain columns on both tables.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, db::Embed)]
pub struct Limits {
    pub memory_mb: u32,
    /// 100 is one full CPU core.
    pub cpu_percent: u32,
    pub disk_mb: u32,
    pub swap_mb: u32,
    pub port_limit: u32,
    pub backup_limit: u32,
    pub database_limit: Option<u32>,
}
