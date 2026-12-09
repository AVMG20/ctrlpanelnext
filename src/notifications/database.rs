use laravel::model::create;
use laravel::notification::{self, Receives};
use serde::{Deserialize, Serialize};

use crate::models::{Notification, NotificationLevel, User};

/// The dashboard channel: stores each message as a `Notification` row for the user's bell.
#[derive(Clone, Copy)]
pub struct Database;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatabaseMessage {
    /// A stable name for what happened, such as `server_ready`.
    pub kind: String,
    pub level: NotificationLevel,
    pub title: String,
    pub body: Option<String>,
    pub url: Option<String>,
}

impl DatabaseMessage {
    pub fn new(kind: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            level: NotificationLevel::Info,
            title: title.into(),
            body: None,
            url: None,
        }
    }

    pub fn level(mut self, level: NotificationLevel) -> Self {
        self.level = level;
        self
    }

    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }
}

#[notification::channel(name = "database")]
impl Database {
    async fn send(user_id: u64, message: DatabaseMessage) -> laravel::Result<()> {
        create!(Notification {
            user_id,
            kind: message.kind,
            level: message.level,
            title: message.title,
            body: message.body,
            url: message.url,
            created_at: laravel::now(),
        })
        .await?;

        Ok(())
    }
}

impl Receives<Database> for User {
    fn route(&self) -> Option<u64> {
        Some(self.id)
    }
}
