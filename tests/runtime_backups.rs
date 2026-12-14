mod support;

use std::path::PathBuf;

use app::models::{Backup, BackupStatus, RestoreStatus, Server, Setting};
use app::runtime::backups::{self, BackupError, RestoreBackup};
use app::runtime::{self};
use app::settings;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use support::FakeDocker;

async fn server_with_world(app: &Application) -> laravel::Result<(Server, PathBuf)> {
    support::scratch_storage().await?;
    FakeDocker::install(app);
    let server = support::installable_server().await?;
    let settings = Setting::get::<settings::Docker>().await?;
    let root = runtime::data_dir(&settings, &server);

    std::fs::create_dir_all(root.join("world"))?;
    std::fs::create_dir_all(root.join("logs"))?;
    std::fs::write(root.join("world/level.dat"), "level")?;
    std::fs::write(root.join("logs/latest.log"), "noise")?;
    std::fs::write(root.join("crash.dmp"), "dump")?;

    Ok((server, root))
}

#[laravel::test]
async fn backups_archive_the_server_with_a_checksum(app: Application) -> laravel::Result<()> {
    let (server, _) = server_with_world(&app).await?;

    let backup = backups::create(&server, "Before the update", vec!["logs".into(), "*.dmp".into()]).await?;

    let backup = Backup::find_or_fail(backup.id).await?;
    assert_eq!(backup.status, BackupStatus::Completed);
    assert!(backup.size_bytes > 0);
    assert_eq!(backup.checksum.as_deref().map(str::len), Some(64));
    assert!(backup.completed_at.is_some());

    let settings = Setting::get::<settings::Docker>().await?;
    assert!(backups::path(&settings, &server, &backup).is_file());
    assert_eq!(backups::list(&server).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn servers_keep_at_most_their_plans_backups(app: Application) -> laravel::Result<()> {
    let (server, _) = server_with_world(&app).await?;
    create!(Backup::factory() { server: &server, status: BackupStatus::Failed }).await?;

    backups::create(&server, "First", Vec::new()).await?;
    let error = backups::create(&server, "Second", Vec::new())
        .await
        .expect_err("the plan allows one");

    assert!(error.is::<BackupError>());
    assert_eq!(error.status(), StatusCode::CONFLICT);
    assert_eq!(server.backups().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn restoring_replaces_the_servers_files(app: Application) -> laravel::Result<()> {
    let (server, root) = server_with_world(&app).await?;
    let backup = backups::create(&server, "Good world", vec!["logs".into(), "*.dmp".into()]).await?;
    let backup = Backup::find_or_fail(backup.id).await?;

    std::fs::write(root.join("world/level.dat"), "griefed")?;
    std::fs::write(root.join("griefer.txt"), "hi")?;

    app.job(RestoreBackup { backup }).await.assert_succeeded();

    assert_eq!(std::fs::read_to_string(root.join("world/level.dat"))?, "level");
    assert!(!root.join("griefer.txt").exists());
    assert!(!root.join("logs").exists(), "ignored paths aren't in the backup");
    assert!(!root.join("crash.dmp").exists());

    Ok(())
}

#[laravel::test]
async fn corrupted_backups_are_not_restored(app: Application) -> laravel::Result<()> {
    let (server, root) = server_with_world(&app).await?;
    let backup = backups::create(&server, "World", Vec::new()).await?;
    let mut backup = Backup::find_or_fail(backup.id).await?;
    update!(backup {
        checksum: Some("0".repeat(64))
    })
    .await?;

    app.job(RestoreBackup { backup: backup.clone() })
        .await
        .assert_succeeded();

    let backup = Backup::find_or_fail(backup.id).await?;
    assert_eq!(backup.restore_status, Some(RestoreStatus::Failed));
    assert_eq!(backup.restore_error, Some(BackupError::Corrupted.to_string()));

    assert_eq!(std::fs::read_to_string(root.join("world/level.dat"))?, "level");

    Ok(())
}

#[laravel::test]
async fn deleting_a_backup_removes_its_archive(app: Application) -> laravel::Result<()> {
    let (server, _) = server_with_world(&app).await?;
    let backup = Backup::find_or_fail(backups::create(&server, "World", Vec::new()).await?.id).await?;
    let settings = Setting::get::<settings::Docker>().await?;
    let path = backups::path(&settings, &server, &backup);

    backups::delete(backup).await?;

    assert!(!path.exists());
    assert_eq!(server.backups().count().await?, 0);

    Ok(())
}
