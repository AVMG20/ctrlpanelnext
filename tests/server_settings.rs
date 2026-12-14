mod support;

use app::models::{Server, ServerStatus, User};
use app::runtime::InstallServer;
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;

async fn server() -> laravel::Result<(Server, User)> {
    support::scratch_storage().await?;
    let server = create!(Server::factory().active() { name: "Survival" }).await?;
    let owner = User::find_or_fail(server.user_id).await?;

    Ok((server, owner))
}

#[laravel::test]
async fn the_settings_tab_shows_the_refund_for_cancelling(app: Application) -> laravel::Result<()> {
    let (server, owner) = server().await?;

    app.get(format!("/servers/{}/settings", server.uuid))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Server/Settings")
        .has("cancellation.refund_formatted")
        .has("cancellation.previewed_at");

    Ok(())
}

#[laravel::test]
async fn owners_rename_their_server(app: Application) -> laravel::Result<()> {
    let (server, owner) = server().await?;
    let url = format!("/servers/{}/settings", server.uuid);

    app.put(&url)
        .acting_as(&owner)
        .json(json!({ "name": "  Creative world  " }))
        .await
        .assert_redirect();
    assert_eq!(Server::find_or_fail(server.id).await?.name, "Creative world");

    app.put(&url)
        .acting_as(&owner)
        .json(json!({ "name": "" }))
        .await
        .assert_invalid(&["name"]);
    app.put(&url)
        .acting_as(&owner)
        .json(json!({ "name": "x".repeat(65) }))
        .await
        .assert_invalid(&["name"]);
    assert_eq!(Server::find_or_fail(server.id).await?.name, "Creative world");

    Ok(())
}

#[laravel::test]
async fn reinstalling_keeps_or_wipes_files_as_chosen(app: Application) -> laravel::Result<()> {
    let (server, owner) = server().await?;
    let queue = queue::fake();
    let url = format!("/servers/{}/reinstalls", server.uuid);

    app.post(&url)
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_invalid(&["keep_data"]);
    queue.assert_nothing_pushed();

    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "keep_data": false }))
        .await
        .assert_redirect();

    assert_eq!(Server::find_or_fail(server.id).await?.status, ServerStatus::Installing);
    queue.assert_pushed_where::<InstallServer>(|job| job.server.id == server.id && job.wipe);

    Ok(())
}

#[laravel::test]
async fn suspended_servers_cannot_be_reinstalled(app: Application) -> laravel::Result<()> {
    support::scratch_storage().await?;
    let server = Server::factory().suspended().create().await?;
    let owner = User::find_or_fail(server.user_id).await?;
    let queue = queue::fake();

    app.post(format!("/servers/{}/reinstalls", server.uuid))
        .acting_as(&owner)
        .json(json!({ "keep_data": true }))
        .await
        .assert_status(409);
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_rename_or_reinstall(app: Application) -> laravel::Result<()> {
    let (server, _) = server().await?;
    let stranger = User::factory().create().await?;

    app.put(format!("/servers/{}/settings", server.uuid))
        .acting_as(&stranger)
        .json(json!({ "name": "Mine" }))
        .await
        .assert_not_found();
    app.post(format!("/servers/{}/reinstalls", server.uuid))
        .acting_as(&stranger)
        .json(json!({ "keep_data": false }))
        .await
        .assert_not_found();

    Ok(())
}
