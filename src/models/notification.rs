use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum NotificationLevel {
    #[default]
    Info,
    Success,
    Warning,
    Danger,
}

/// A dashboard notification, written by the `notifications::Database` channel.
#[model]
pub struct Notification {
    pub id: u64,
    pub user_id: u64,
    /// What happened, such as `server_ready`, so the frontend can pick an icon.
    pub kind: String,
    #[default]
    pub level: NotificationLevel,
    pub title: String,
    pub body: Option<String>,
    pub url: Option<String>,
    pub read_at: Option<Timestamp>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl Notification {
    pub fn is_unread() -> laravel::db::Condition {
        Notification::read_at.is_null()
    }
}

/// Notifications belong to one user; anyone else gets a `404`.
pub struct NotificationPolicy;

#[policy]
impl NotificationPolicy {
    pub fn update(user: &User, notification: &Notification) -> Access {
        if user.id == notification.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Notification)]
pub struct NotificationFactory;

impl NotificationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Notification> {
        create!(Notification {
            user: User::factory(),
            kind: "general",
            title: fake.sentence(),
            created_at: laravel::now(),
        })
    }
}
