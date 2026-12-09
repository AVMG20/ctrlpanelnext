//! Marking every notification read at once.

use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Notification, User};

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    update!(user.notifications().filter(Notification::is_unread()) {
        read_at: laravel::now(),
    })
    .await?;

    Ok(Redirect::back())
}
