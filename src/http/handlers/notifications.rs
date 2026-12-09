//! The notification bell's full list, and opening one notification, which marks it read.

pub mod reads;

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Notification, NotificationPolicy, User};

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let notifications = user
        .notifications()
        .order_by(Notification::created_at.desc())
        .order_by(Notification::id.desc())
        .paginate(20)
        .await?;

    Ok(inertia::render("Notifications/Index", props! { notifications }))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut notification: Notification,
) -> laravel::Result<Redirect> {
    user.authorize(NotificationPolicy::update, &notification).await?;

    if notification.read_at.is_none() {
        update!(notification {
            read_at: laravel::now()
        })
        .await?;
    }

    Ok(match &notification.url {
        Some(url) if url.starts_with('/') => Redirect::to(url),
        _ => Redirect::back(),
    })
}
