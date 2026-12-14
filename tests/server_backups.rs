mod support;

use std::path::PathBuf;

use app::models::{
    Allocation, Backup, BackupStatus, GameTemplate, Limits, Notification, RestoreStatus, Server, Setting, User,
};
use app::runtime::backups::RestoreBackup;
use app::runtime::{self, backups, spec};
use app::settings;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use support::FakeDocker;

/// A running server with three backup slots and a world, owned by a customer.
async fn server_with_world(app: &Application) -> laravel::Result<(Server, User, PathBuf, std::sync::Arc<FakeDocker>)> {
    support::scratch_storage().await?;
    let docker = FakeDocker::install(app);
    let owner = User::factory().create().await?;
    let mut server = create!(Server::factory().active() { user: &owner, name: "Survival" }).await?;
    update!(server {
        limits: Limits {
            backup_limit: 3,
            ..server.limits
        }
    })
    .await?;
    docker.put_running(&spec::container_name(&server));
    create!(Allocation::factory() {
        server_id: Some(server.id),
        is_primary: true,
    })
    .await?;

    let settings = Setting::get::<settings::Docker>().await?;
    let root = runtime::data_dir(&settings, &server);
    std::fs::create_dir_all(root.join("world"))?;
    std::fs::write(root.join("world/level.dat"), "level")?;

    Ok((server, owner, root, docker))
}

fn url(server: &Server, path: &str) -> String {
    format!("/servers/{}/{path}", server.uuid)
}

#[laravel::test]
async fn owners_see_their_backups_and_slots(app: Application) -> laravel::Result<()> {
    let (server, owner, _, _) = server_with_world(&app).await?;
    create!(Backup::factory() { server: &server, name: "Before 1.21", status: BackupStatus::Completed, size_bytes: 2048_i64 }).await?;

    app.get(url(&server, "backups"))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Server/Backups")
        .equals("backup_limit", 3)
        .has_count("backups", 1)
        .equals("backups.0.name", "Before 1.21")
        .equals("backups.0.status", "completed")
        .equals("backups.0.size_bytes", 2048);

    Ok(())
}

#[laravel::test]
async fn owners_create_backups_up_to_their_plans_limit(app: Application) -> laravel::Result<()> {
    let (server, owner, _, _) = server_with_world(&app).await?;

    app.post(url(&server, "backups"))
        .acting_as(&owner)
        .json(json!({ "name": "Before the update" }))
        .await
        .assert_created()
        .assert_json(json!({ "name": "Before the update" }));
    app.post(url(&server, "backups"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_created();
    app.post(url(&server, "backups"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_created();

    app.post(url(&server, "backups"))
        .acting_as(&owner)
        .json(json!({ "name": "One too many" }))
        .await
        .assert_status(409)
        .assert_json(json!({
            "message": "This server already has as many backups as its plan allows. Delete one first."
        }));

    let made = backups::list(&server).await?;
    assert_eq!(made.len(), 3);
    assert!(made.iter().all(|backup| backup.status == BackupStatus::Completed));
    assert!(made.iter().any(|backup| backup.name.starts_with("Backup ")));

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_reach_the_backups(app: Application) -> laravel::Result<()> {
    let (server, _, _, _) = server_with_world(&app).await?;
    let backup = backups::create(&server, "World", Vec::new()).await?;
    let stranger = User::factory().create().await?;

    app.get(url(&server, "backups"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post(url(&server, "backups"))
        .acting_as(&stranger)
        .json(json!({}))
        .await
        .assert_not_found();
    app.get(url(&server, &format!("backups/{}/downloads", backup.uuid)))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post(url(&server, &format!("backups/{}/restorations", backup.uuid)))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.delete(url(&server, &format!("backups/{}", backup.uuid)))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    assert_eq!(server.backups().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn backups_of_another_server_are_not_found(app: Application) -> laravel::Result<()> {
    let (server, owner, _, _) = server_with_world(&app).await?;
    let (other, _, _, _) = server_with_world(&app).await?;
    let foreign = backups::create(&other, "Theirs", Vec::new()).await?;

    app.get(url(&server, &format!("backups/{}/downloads", foreign.uuid)))
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.delete(url(&server, &format!("backups/{}", foreign.uuid)))
        .acting_as(&owner)
        .await
        .assert_not_found();

    assert_eq!(other.backups().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn finished_backups_download_as_archives(app: Application) -> laravel::Result<()> {
    let (server, owner, _, _) = server_with_world(&app).await?;
    let backup = backups::create(&server, "Before update", Vec::new()).await?;
    let pending = create!(Backup::factory() { server: &server }).await?;

    let download = app
        .get(url(&server, &format!("backups/{}/downloads", backup.uuid)))
        .acting_as(&owner)
        .await;
    download.assert_ok().assert_download("survival-before-update.tar.gz");
    let backup = Backup::find_or_fail(backup.id).await?;
    assert_eq!(
        download.header("content-length").map(str::to_owned),
        Some(backup.size_bytes.to_string())
    );

    app.get(url(&server, &format!("backups/{}/downloads", pending.uuid)))
        .acting_as(&owner)
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn restoring_a_running_server_brings_back_its_files_and_starts_it_again(app: Application) -> laravel::Result<()> {
    let (server, owner, root, docker) = server_with_world(&app).await?;
    let template = GameTemplate::find_or_fail(server.game_template_id).await?;
    *docker.stop_on.lock().unwrap() = Some(template.stop_command.clone());
    let backup = backups::create(&server, "Good world", Vec::new()).await?;
    std::fs::write(root.join("world/level.dat"), "griefed")?;
    std::fs::write(root.join("griefer.txt"), "hi")?;

    app.post(url(&server, &format!("backups/{}/restorations", backup.uuid)))
        .acting_as(&owner)
        .await
        .assert_status(202);

    assert_eq!(std::fs::read_to_string(root.join("world/level.dat"))?, "level");
    assert!(!root.join("griefer.txt").exists());
    assert!(
        docker
            .stdin
            .lock()
            .unwrap()
            .iter()
            .any(|(_, line)| *line == template.stop_command),
        "the server is stopped for the restore"
    );
    let container = docker.container(&spec::container_name(&server)).expect("the container");
    assert!(container.running, "the server was running, so it's started again");

    let backup = Backup::find_or_fail(backup.id).await?;
    assert_eq!(backup.restore_status, Some(RestoreStatus::Restored));
    assert!(backup.restart_after_restore);
    assert!(backup.restore_finished_at.is_some());

    app.get(url(&server, "backups"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("backups.0.restore.status", "restored")
        .equals("backups.0.restore.restarts_server", true);

    Ok(())
}

#[laravel::test]
async fn a_stopped_server_stays_stopped_after_a_restore(app: Application) -> laravel::Result<()> {
    let (server, owner, _, docker) = server_with_world(&app).await?;
    docker.containers.lock().unwrap().clear();
    let backup = backups::create(&server, "World", Vec::new()).await?;

    app.post(url(&server, &format!("backups/{}/restorations", backup.uuid)))
        .acting_as(&owner)
        .await
        .assert_status(202);

    let backup = Backup::find_or_fail(backup.id).await?;
    assert_eq!(backup.restore_status, Some(RestoreStatus::Restored));
    assert!(!backup.restart_after_restore);
    assert!(docker.container(&spec::container_name(&server)).is_none());

    Ok(())
}

#[laravel::test]
async fn a_server_being_restored_refuses_changes(app: Application) -> laravel::Result<()> {
    let (server, owner, root, _) = server_with_world(&app).await?;
    let other = backups::create(&server, "Older", Vec::new()).await?;
    let mut restoring = Backup::find_or_fail(backups::create(&server, "World", Vec::new()).await?.id).await?;
    update!(restoring {
        restore_status: Some(RestoreStatus::Restoring),
        restore_started_at: Some(laravel::now()),
    })
    .await?;
    let restoring_message = "This server is being restored from a backup. Try again once the restore is done.";

    app.post(url(&server, "power"))
        .acting_as(&owner)
        .json(json!({ "action": "start" }))
        .await
        .assert_status(409)
        .assert_json(json!({ "message": restoring_message }));
    app.put(url(&server, "files?path=server.properties"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .header("content-type", "text/plain")
        .body("motd=Mid-restore")
        .await
        .assert_status(409);
    app.post(url(&server, "files/directories"))
        .acting_as(&owner)
        .json(json!({ "path": "plugins" }))
        .await
        .assert_status(409);
    app.delete(url(&server, "files"))
        .acting_as(&owner)
        .json(json!({ "paths": ["world"] }))
        .await
        .assert_status(409);
    app.post(url(&server, &format!("backups/{}/restorations", other.uuid)))
        .acting_as(&owner)
        .header("accept", "application/json")
        .await
        .assert_status(409);
    app.post(url(&server, "backups"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_status(409);
    app.delete(url(&server, &format!("backups/{}", restoring.uuid)))
        .acting_as(&owner)
        .header("accept", "application/json")
        .await
        .assert_status(409);

    assert!(root.join("world/level.dat").exists());
    assert!(!root.join("plugins").exists());
    app.get(url(&server, "files"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("restoring", true);

    Ok(())
}

#[laravel::test]
async fn a_restore_that_never_finished_stops_blocking_the_server(app: Application) -> laravel::Result<()> {
    let (server, owner, root, _) = server_with_world(&app).await?;
    let mut stuck = Backup::find_or_fail(backups::create(&server, "World", Vec::new()).await?.id).await?;
    update!(stuck {
        restore_status: Some(RestoreStatus::Restoring),
        restore_started_at: Some(laravel::now().minus(3.hours())),
    })
    .await?;

    app.post(url(&server, "files/directories"))
        .acting_as(&owner)
        .json(json!({ "path": "plugins" }))
        .await
        .assert_created();
    assert!(root.join("plugins").is_dir());

    Ok(())
}

#[laravel::test]
async fn a_corrupted_backup_fails_its_restore_and_tells_the_owner(app: Application) -> laravel::Result<()> {
    let (server, owner, root, docker) = server_with_world(&app).await?;
    let mut backup = Backup::find_or_fail(backups::create(&server, "World", Vec::new()).await?.id).await?;
    update!(backup {
        checksum: Some("0".repeat(64))
    })
    .await?;
    std::fs::write(root.join("world/level.dat"), "newer")?;

    let queue = queue::fake();
    app.post(url(&server, &format!("backups/{}/restorations", backup.uuid)))
        .acting_as(&owner)
        .await
        .assert_status(202);
    queue.assert_pushed_where::<RestoreBackup>(|job| job.backup.id == backup.id);
    let backup = Backup::find_or_fail(backup.id).await?;
    assert_eq!(backup.restore_status, Some(RestoreStatus::Restoring));

    app.job(RestoreBackup { backup: backup.clone() })
        .await
        .assert_succeeded();

    let backup = Backup::find_or_fail(backup.id).await?;
    assert_eq!(backup.restore_status, Some(RestoreStatus::Failed));
    assert_eq!(
        backup.restore_error.as_deref(),
        Some("This backup's file doesn't match its checksum, so it wasn't restored.")
    );
    assert_eq!(std::fs::read_to_string(root.join("world/level.dat"))?, "newer");
    assert!(
        docker.container(&spec::container_name(&server)).unwrap().running,
        "the server was never stopped"
    );

    let notice = Notification::query()
        .filter(Notification::user_id.eq(owner.id))
        .first()
        .await?
        .expect("the owner is notified");
    assert_eq!(notice.kind, "restore_failed");
    assert_eq!(notice.title, "Restoring Survival failed");
    assert_eq!(
        notice.url.as_deref(),
        Some(format!("/servers/{}/backups", server.uuid).as_str())
    );

    app.get(url(&server, "backups"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("backups.0.restore.status", "failed")
        .equals(
            "backups.0.restore.error",
            "This backup's file doesn't match its checksum, so it wasn't restored.",
        );

    Ok(())
}

#[laravel::test]
async fn a_failed_backup_keeps_its_reason_and_tells_the_owner(app: Application) -> laravel::Result<()> {
    let (server, owner, root, _) = server_with_world(&app).await?;
    std::fs::remove_dir_all(&root)?;

    app.post(url(&server, "backups"))
        .acting_as(&owner)
        .json(json!({ "name": "Doomed" }))
        .await
        .assert_created();

    let backup = backups::list(&server).await?.remove(0);
    assert_eq!(backup.status, BackupStatus::Failed);
    assert_eq!(backup.error.as_deref(), Some("This server isn't ready yet."));

    let notice = Notification::query()
        .filter(Notification::user_id.eq(owner.id))
        .first()
        .await?
        .expect("the owner is notified");
    assert_eq!(notice.kind, "backup_failed");
    assert_eq!(notice.body.as_deref(), Some("Doomed: This server isn't ready yet."));

    Ok(())
}

#[laravel::test]
async fn deleting_removes_the_backup_but_not_one_in_progress(app: Application) -> laravel::Result<()> {
    let (server, owner, _, _) = server_with_world(&app).await?;
    let backup = backups::create(&server, "World", Vec::new()).await?;
    let pending = create!(Backup::factory() { server: &server }).await?;

    app.delete(url(&server, &format!("backups/{}", backup.uuid)))
        .acting_as(&owner)
        .await
        .assert_no_content();
    app.delete(url(&server, &format!("backups/{}", pending.uuid)))
        .acting_as(&owner)
        .header("accept", "application/json")
        .await
        .assert_status(409);

    let left = backups::list(&server).await?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, pending.id);

    Ok(())
}
