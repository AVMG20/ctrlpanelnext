//! Server notices shown on the dashboard bell: work the customer started that failed after they
//! left the page.

use laravel::notification;

use crate::models::{NotificationLevel, User};
use crate::notifications::{Database, DatabaseMessage};

/// A backup couldn't be made.
pub struct BackupFailedNotice {
    pub server_name: String,
    pub server_uuid: String,
    pub backup_name: String,
    pub reason: String,
}

#[notification]
impl BackupFailedNotice {
    #[via(Database)]
    fn database(&self, _user: &User) -> DatabaseMessage {
        DatabaseMessage::new("backup_failed", format!("Backup of {} failed", self.server_name))
            .level(NotificationLevel::Danger)
            .body(format!("{}: {}", self.backup_name, self.reason))
            .url(format!("/servers/{}/backups", self.server_uuid))
    }
}

/// Restoring a backup failed, so the server's files may not be what the customer expects.
pub struct RestoreFailedNotice {
    pub server_name: String,
    pub server_uuid: String,
    pub backup_name: String,
    pub reason: String,
}

#[notification]
impl RestoreFailedNotice {
    #[via(Database)]
    fn database(&self, _user: &User) -> DatabaseMessage {
        DatabaseMessage::new("restore_failed", format!("Restoring {} failed", self.server_name))
            .level(NotificationLevel::Danger)
            .body(format!("{}: {}", self.backup_name, self.reason))
            .url(format!("/servers/{}/backups", self.server_uuid))
    }
}
