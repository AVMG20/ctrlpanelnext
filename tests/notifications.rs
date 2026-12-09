use app::models::{Notification, NotificationLevel, User};
use app::notifications::{Database, DatabaseMessage};
use laravel::model::create;
use laravel::notification;
use laravel::testing::prelude::*;

struct ServerReady {
    name: String,
}

#[notification]
impl ServerReady {
    #[via(Database)]
    fn database(&self, _user: &User) -> DatabaseMessage {
        DatabaseMessage::new("server_ready", format!("{} is ready", self.name))
            .level(NotificationLevel::Success)
            .body("Your server finished installing.")
            .url("/servers")
    }
}

#[laravel::test]
async fn database_notifications_are_stored_for_the_bell(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    notification::to(&user)
        .send(ServerReady {
            name: "Survival".into(),
        })
        .await?;

    app.assert_database_has(
        "notifications",
        json!({
            "user_id": user.id,
            "kind": "server_ready",
            "level": "success",
            "title": "Survival is ready",
            "url": "/servers",
            "read_at": null,
        }),
    )
    .await;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("notifications.unread_count", 1);

    Ok(())
}

#[laravel::test]
async fn read_and_other_users_notifications_are_not_counted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Notification::factory() { user: &user, read_at: laravel::now() }).await?;
    Notification::factory().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("notifications.unread_count", 0);

    Ok(())
}
