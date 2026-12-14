mod support;

use std::sync::Arc;

use app::http::handlers::servers::live;
use app::models::{Backup, RestoreStatus, Server, ServerStatus, User};
use app::realtime::{Hub, Resume, Topic};
use app::runtime::{self, PowerAction, PowerServer, PowerState, spec};
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::Value;
use support::FakeDocker;

async fn running_server(app: &Application) -> laravel::Result<(Server, Arc<FakeDocker>)> {
    support::scratch_storage().await?;
    let docker = FakeDocker::install(app);
    let server = create!(Server::factory().active() { name: "Survival" }).await?;
    docker.put_running(&spec::container_name(&server));

    Ok((server, docker))
}

fn url(server: &Server) -> String {
    format!("/servers/{}/live", server.uuid)
}

fn topic() -> Arc<Topic> {
    let viewer = Hub::default().join("test", |_| {});
    Arc::clone(viewer.topic())
}

fn frames(frames: &[axum::extract::ws::Utf8Bytes]) -> Vec<Value> {
    frames
        .iter()
        .map(|frame| serde_json::from_str(frame.as_str()).unwrap())
        .collect()
}

#[laravel::test]
async fn guests_are_sent_to_log_in(app: Application) -> laravel::Result<()> {
    let (server, _) = running_server(&app).await?;

    app.get(url(&server)).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_find_the_live_connection(app: Application) -> laravel::Result<()> {
    let (server, _) = running_server(&app).await?;
    let stranger = User::factory().create().await?;

    app.get(url(&server))
        .acting_as(&stranger)
        .header("connection", "upgrade")
        .header("upgrade", "websocket")
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn owners_and_admins_reach_the_upgrade(app: Application) -> laravel::Result<()> {
    let (server, _) = running_server(&app).await?;
    let owner = User::find_or_fail(server.user_id).await?;
    let admin = User::factory().admin().create().await?;

    // The test client has no connection to upgrade, so passing every check ends at Axum's 426...
    for user in [&owner, &admin] {
        app.get(url(&server))
            .acting_as(user)
            .header("connection", "upgrade")
            .header("upgrade", "websocket")
            .header("sec-websocket-version", "13")
            .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
            .header("origin", "http://localhost")
            .header("host", "localhost")
            .await
            .assert_status(426);
    }

    Ok(())
}

#[laravel::test]
async fn other_sites_cannot_open_the_connection(app: Application) -> laravel::Result<()> {
    let (server, _) = running_server(&app).await?;
    let owner = User::find_or_fail(server.user_id).await?;

    app.get(url(&server))
        .acting_as(&owner)
        .header("connection", "upgrade")
        .header("upgrade", "websocket")
        .header("origin", "https://evil.example")
        .header("host", "localhost")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn commands_reach_the_console_and_echo_to_every_viewer(app: Application) -> laravel::Result<()> {
    let (server, docker) = running_server(&app).await?;
    let owner = User::find_or_fail(server.user_id).await?;
    let topic = topic();

    let answer = live::respond(
        owner,
        server.clone(),
        Arc::clone(&topic),
        json!({ "type": "command", "command": "say hello" }),
    )
    .await;

    assert!(answer.is_none());
    assert_eq!(
        *docker.stdin.lock().unwrap(),
        [(spec::container_name(&server), "say hello".to_owned())]
    );
    let (sent, _) = topic.subscribe(None);
    assert!(frames(&sent).iter().any(|frame| {
        frame["type"] == "line" && frame["data"].as_str().is_some_and(|line| line.contains("> say hello"))
    }));

    Ok(())
}

#[laravel::test]
async fn refused_messages_answer_with_an_error(app: Application) -> laravel::Result<()> {
    let (mut server, docker) = running_server(&app).await?;
    let owner = User::find_or_fail(server.user_id).await?;
    let stranger = User::factory().create().await?;

    let unknown = live::respond(owner.clone(), server.clone(), topic(), json!({ "type": "explode" })).await;
    let multiline = live::respond(
        owner.clone(),
        server.clone(),
        topic(),
        json!({ "type": "command", "command": "say hi\nop griefer" }),
    )
    .await;
    let foreign = live::respond(
        stranger,
        server.clone(),
        topic(),
        json!({ "type": "command", "command": "op stranger" }),
    )
    .await;
    update!(server {
        status: ServerStatus::Suspended
    })
    .await?;
    let suspended = live::respond(owner, server, topic(), json!({ "type": "command", "command": "list" })).await;

    for (answer, message) in [
        (unknown, "isn't understood"),
        (multiline, "line breaks"),
        (foreign, "went wrong"),
        (suspended, "suspended"),
    ] {
        let answer: Value = serde_json::from_str(answer.expect("an error frame").as_str())?;
        assert_eq!(answer["type"], "error");
        assert!(
            answer["data"]["message"].as_str().unwrap().contains(message),
            "{answer}"
        );
    }
    assert!(docker.stdin.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test]
async fn power_actions_are_queued_and_show_as_stopping_at_once(app: Application) -> laravel::Result<()> {
    let (server, _) = running_server(&app).await?;
    let owner = User::find_or_fail(server.user_id).await?;
    let queue = queue::fake();

    let answer = live::respond(
        owner,
        server.clone(),
        topic(),
        json!({ "type": "power", "action": "stop" }),
    )
    .await;

    assert!(answer.is_none());
    queue.assert_pushed_where::<PowerServer>(|job| job.action == PowerAction::Stop);
    assert_eq!(runtime::power_state(&server).await?.0, PowerState::Stopping);

    Ok(())
}

#[laravel::test]
async fn a_start_shows_as_starting_before_the_job_runs(app: Application) -> laravel::Result<()> {
    let (server, docker) = running_server(&app).await?;
    docker.containers.lock().unwrap().clear();
    let _queue = queue::fake();

    assert_eq!(runtime::power_state(&server).await?.0, PowerState::Stopped);

    runtime::power(&server, PowerAction::Start).await?;

    assert_eq!(runtime::power_state(&server).await?.0, PowerState::Starting);

    Ok(())
}

#[laravel::test]
async fn a_restore_in_progress_reads_as_restoring(app: Application) -> laravel::Result<()> {
    let (server, _) = running_server(&app).await?;

    create!(Backup::factory() {
        server: &server,
        restore_status: RestoreStatus::Restoring,
        restore_started_at: laravel::now().timestamp(),
    })
    .await?;

    assert_eq!(runtime::power_state(&server).await?.0, PowerState::Restoring);

    Ok(())
}

#[laravel::test]
async fn an_unreachable_docker_reads_as_node_offline(app: Application) -> laravel::Result<()> {
    let (server, docker) = running_server(&app).await?;

    docker.go_offline();

    assert_eq!(runtime::power_state(&server).await?.0, PowerState::NodeOffline);

    Ok(())
}

#[laravel::test]
async fn reconnecting_viewers_resume_after_their_last_line(_app: Application) -> laravel::Result<()> {
    let topic = topic();
    for line in ["one", "two", "three"] {
        topic.append("line", line);
    }
    topic.remember("state", json!({ "state": "running" }));

    let (first, _) = topic.subscribe(None);
    let first = frames(&first);
    let epoch = first[0]["data"]["epoch"].as_str().unwrap().to_owned();
    assert_eq!(first[1]["type"], "reset");
    assert_eq!(
        first.iter().filter(|frame| frame["type"] == "line").count(),
        3,
        "a new viewer gets the whole journal"
    );
    assert_eq!(first.last().unwrap()["type"], "state");

    topic.append("line", "four");
    let (resumed, _) = topic.subscribe(Some(&Resume {
        epoch: epoch.clone(),
        after: 1,
    }));
    let lines: Vec<Value> = frames(&resumed)
        .into_iter()
        .filter(|frame| frame["type"] == "line")
        .collect();
    assert_eq!(
        lines.iter().map(|frame| frame["data"].clone()).collect::<Vec<_>>(),
        [json!("three"), json!("four")]
    );
    assert!(!frames(&resumed).iter().any(|frame| frame["type"] == "reset"));

    let (elsewhere, _) = topic.subscribe(Some(&Resume {
        epoch: "another".into(),
        after: 1,
    }));
    assert_eq!(
        frames(&elsewhere)[1]["type"],
        "reset",
        "a viewer from an older topic starts over"
    );

    Ok(())
}

#[laravel::test]
async fn a_topic_closes_once_its_last_viewer_is_gone_for_the_grace_period(_app: Application) -> laravel::Result<()> {
    let hub = Arc::new(Hub::default());
    let mut started = 0;
    let viewer = hub.join("server:1", |_| started += 1);
    let second = hub.join("server:1", |_| started += 1);
    assert_eq!(started, 1, "one source serves every viewer");
    assert_eq!(viewer.topic().viewers(), 2);

    let topic = Arc::clone(viewer.topic());
    drop(viewer);
    drop(second);
    tokio::time::timeout(
        std::time::Duration::from_secs(2),
        hub.abandoned(&topic, std::time::Duration::from_millis(50)),
    )
    .await
    .expect("the topic is abandoned");

    assert!(hub.topic("server:1").is_none());

    Ok(())
}
