mod support;

use app::models::{Server, ServerStatus, User};
use app::runtime::{PowerAction, PowerServer, spec};
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use support::FakeDocker;

async fn running_server(app: &Application) -> laravel::Result<(Server, std::sync::Arc<FakeDocker>)> {
    support::scratch_storage().await?;
    let docker = FakeDocker::install(app);
    let server = create!(Server::factory().active() { name: "Survival" }).await?;
    docker.put_running(&spec::container_name(&server));

    Ok((server, docker))
}

fn url(server: &Server, path: &str) -> String {
    format!("/servers/{}/{path}", server.uuid)
}

#[laravel::test]
async fn other_customers_cannot_send_commands_or_power_actions(app: Application) -> laravel::Result<()> {
    let (server, docker) = running_server(&app).await?;
    let stranger = User::factory().create().await?;

    app.post(url(&server, "commands"))
        .acting_as(&stranger)
        .json(json!({ "command": "op stranger" }))
        .await
        .assert_not_found();
    app.post(url(&server, "power"))
        .acting_as(&stranger)
        .json(json!({ "action": "kill" }))
        .await
        .assert_not_found();

    assert!(docker.stdin.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test]
async fn owners_and_admins_send_commands(app: Application) -> laravel::Result<()> {
    let (server, docker) = running_server(&app).await?;
    let owner = User::find_or_fail(server.user_id).await?;
    let admin = User::factory().admin().create().await?;
    let name = spec::container_name(&server);

    app.post(url(&server, "commands"))
        .acting_as(&owner)
        .json(json!({ "command": "say hello" }))
        .await
        .assert_no_content();
    app.post(url(&server, "commands"))
        .acting_as(&admin)
        .json(json!({ "command": "save-all" }))
        .await
        .assert_no_content();

    assert_eq!(
        *docker.stdin.lock().unwrap(),
        [(name.clone(), "say hello".to_owned()), (name, "save-all".to_owned())]
    );

    Ok(())
}

#[laravel::test]
async fn commands_must_be_one_line(app: Application) -> laravel::Result<()> {
    let (server, docker) = running_server(&app).await?;
    let owner = User::find_or_fail(server.user_id).await?;

    app.post(url(&server, "commands"))
        .acting_as(&owner)
        .json(json!({ "command": "" }))
        .await
        .assert_unprocessable();
    app.post(url(&server, "commands"))
        .acting_as(&owner)
        .json(json!({ "command": "say hi\nop griefer" }))
        .await
        .assert_unprocessable();

    assert!(docker.stdin.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test]
async fn suspended_servers_take_no_commands_or_starts(app: Application) -> laravel::Result<()> {
    let (mut server, docker) = running_server(&app).await?;
    update!(server {
        status: ServerStatus::Suspended
    })
    .await?;
    let owner = User::find_or_fail(server.user_id).await?;
    let queue = queue::fake();

    app.post(url(&server, "commands"))
        .acting_as(&owner)
        .json(json!({ "command": "say hi" }))
        .await
        .assert_status(409);
    app.post(url(&server, "power"))
        .acting_as(&owner)
        .json(json!({ "action": "start" }))
        .await
        .assert_status(409);

    assert!(docker.stdin.lock().unwrap().is_empty());
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn power_actions_are_queued_for_the_owner(app: Application) -> laravel::Result<()> {
    let (server, _) = running_server(&app).await?;
    let owner = User::find_or_fail(server.user_id).await?;
    let queue = queue::fake();

    app.post(url(&server, "power"))
        .acting_as(&owner)
        .json(json!({ "action": "restart" }))
        .await
        .assert_status(202);
    app.post(url(&server, "power"))
        .acting_as(&owner)
        .json(json!({ "action": "explode" }))
        .await
        .assert_unprocessable();

    queue.assert_pushed_times::<PowerServer>(1);
    queue.assert_pushed_where::<PowerServer>(|job| job.action == PowerAction::Restart);

    Ok(())
}

#[laravel::test]
async fn commands_are_rate_limited(app: Application) -> laravel::Result<()> {
    let (server, _) = running_server(&app).await?;
    let owner = User::find_or_fail(server.user_id).await?;

    for _ in 0..30 {
        app.post(url(&server, "commands"))
            .acting_as(&owner)
            .json(json!({ "command": "list" }))
            .await
            .assert_no_content();
    }

    app.post(url(&server, "commands"))
        .acting_as(&owner)
        .json(json!({ "command": "list" }))
        .await
        .assert_status(429);

    Ok(())
}
