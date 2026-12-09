use app::models::{Notification, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn recent_notifications_are_shared_with_every_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Notification::factory() { user: &user, title: "Older" }).await?;
    create!(Notification::factory() { user: &user, title: "Newest" }).await?;
    Notification::factory().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("notifications.recent", 2)
        .equals("notifications.recent.0.title", "Newest");

    Ok(())
}

#[laravel::test]
async fn the_notifications_page_lists_only_the_users_notifications(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Notification::factory() { user: &user }).await?;
    Notification::factory().create().await?;

    app.get("/notifications")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Notifications/Index")
        .has_count("notifications.data", 1);

    Ok(())
}

#[laravel::test]
async fn opening_a_notification_marks_it_read_and_follows_its_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let notification = create!(Notification::factory() { user: &user, url: "/billing" }).await?;

    app.patch(format!("/notifications/{}", notification.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/billing");

    assert!(Notification::find_or_fail(notification.id).await?.read_at.is_some());

    Ok(())
}

#[laravel::test]
async fn other_users_notifications_cannot_be_opened(app: Application) -> laravel::Result<()> {
    let notification = Notification::factory().create().await?;
    let stranger = User::factory().create().await?;

    app.patch(format!("/notifications/{}", notification.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    assert!(Notification::find_or_fail(notification.id).await?.read_at.is_none());

    Ok(())
}

#[laravel::test]
async fn marking_all_read_leaves_other_users_alone(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Notification::factory() { user: &user }).await?;
    create!(Notification::factory() { user: &user }).await?;
    let other = Notification::factory().create().await?;

    app.post("/notifications/reads")
        .acting_as(&user)
        .from("/dashboard")
        .await
        .assert_redirect_to("/dashboard");

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("notifications.unread_count", 0);
    assert!(Notification::find_or_fail(other.id).await?.read_at.is_none());

    Ok(())
}
