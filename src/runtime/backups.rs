//! Server backups: gzipped tars of the data directory, stored outside it under the configured
//! backups path, with a SHA-256 checksum verified before every restore. Creating and restoring
//! run as queued jobs that record their outcome on the `backups` row.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use laravel::errors::Status;
use laravel::model::{create, update};
use laravel::notification;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use sha2::{Digest, Sha256};

use crate::models::{Backup, BackupStatus, RestoreStatus, Server, User};
use crate::notifications::{BackupFailedNotice, RestoreFailedNotice};
use crate::runtime::archives::{self, ArchiveKind};
use crate::runtime::{self, Docker, RuntimeError, disk, files, jobs, spec};
use crate::settings;

/// How long a backup or restore job may run; one still marked as running after this crashed.
const JOB_TIMEOUT_HOURS: i64 = 2;

#[derive(Debug, thiserror::Error, Status)]
pub enum BackupError {
    #[error("This server already has as many backups as its plan allows. Delete one first.")]
    #[status(409)]
    LimitReached,

    #[error("This backup isn't finished.")]
    #[status(409)]
    NotCompleted,

    #[error("This backup is still being made. Delete it once it's finished.")]
    #[status(409)]
    InProgress,

    #[error("This backup's file doesn't match its checksum, so it wasn't restored.")]
    #[status(422)]
    Corrupted,

    #[error("This backup's file is missing, so it can't be restored.")]
    #[status(422)]
    Missing,
}

/// The server's backups, newest first.
pub async fn list(server: &Server) -> laravel::Result<Vec<Backup>> {
    server
        .backups()
        .order_by(Backup::created_at.desc())
        .order_by(Backup::id.desc())
        .get()
        .await
}

/// Starts a backup, unless the server already has as many as its plan allows. `ignored` lists
/// relative paths (`logs`, `cache/tmp`) and `*.ext` patterns to leave out.
pub async fn create(server: &Server, name: &str, ignored: Vec<String>) -> laravel::Result<Backup> {
    guard_restoring(server).await?;

    let kept = server
        .backups()
        .filter(Backup::status.ne(BackupStatus::Failed))
        .count()
        .await?;

    if kept >= u64::from(server.limits.backup_limit) {
        return Err(BackupError::LimitReached.into());
    }

    let backup = create!(Backup {
        uuid: laravel::str::uuid(),
        server,
        name,
    })
    .await?;

    CreateBackup {
        backup: backup.clone(),
        ignored,
    }
    .dispatch()
    .await?;

    Ok(backup)
}

/// Queues restoring a completed backup over the server's files. The server is stopped first and,
/// if it was running, started again once its files are back. Until then the server counts as
/// restoring: power actions, file changes, and other backups and restores are refused.
pub async fn restore(backup: &Backup) -> laravel::Result<()> {
    if backup.status != BackupStatus::Completed {
        return Err(BackupError::NotCompleted.into());
    }

    let server = Server::find_or_fail(backup.server_id).await?;
    guard_restoring(&server).await?;

    let docker = laravel::resolve::<dyn Docker>().await?;
    let running = docker
        .inspect_container(&spec::container_name(&server))
        .await?
        .is_some_and(|info| info.running);

    let mut backup = backup.clone();
    update!(backup {
        restore_status: Some(RestoreStatus::Restoring),
        restore_error: None::<String>,
        restart_after_restore: running,
        restore_started_at: Some(laravel::now()),
        restore_finished_at: None::<laravel::time::Timestamp>,
    })
    .await?;

    RestoreBackup { backup }.dispatch().await?;

    Ok(())
}

/// Whether one of the server's backups is being restored over its files right now.
pub async fn is_restoring(server: &Server) -> laravel::Result<bool> {
    server
        .backups()
        .filter(Backup::restore_status.eq(RestoreStatus::Restoring))
        .filter(Backup::restore_started_at.gt(laravel::now().minus(JOB_TIMEOUT_HOURS.hours())))
        .exists()
        .await
}

/// Refuses work that would race a restore for the server's files or container.
pub async fn guard_restoring(server: &Server) -> laravel::Result<()> {
    if is_restoring(server).await? {
        return Err(RuntimeError::Restoring.into());
    }

    Ok(())
}

/// Deletes a backup and its archive. A pending backup is still being written, and a restoring
/// one is being read, so neither can be deleted until its job has had time to finish or fail.
pub async fn delete(backup: Backup) -> laravel::Result<()> {
    let running_since = |started: Option<laravel::time::Timestamp>| {
        started.is_some_and(|started| !started.plus(JOB_TIMEOUT_HOURS.hours()).is_past())
    };

    if backup.status == BackupStatus::Pending && running_since(Some(backup.created_at)) {
        return Err(BackupError::InProgress.into());
    }

    if backup.restore_status == Some(RestoreStatus::Restoring) && running_since(backup.restore_started_at) {
        return Err(RuntimeError::Restoring.into());
    }

    let settings = runtime::docker_settings().await?;
    let server = Server::find_or_fail(backup.server_id).await?;

    tokio::fs::remove_file(path(&settings, &server, &backup)).await.ok();
    backup.delete().await?;

    Ok(())
}

/// Opens a completed backup's archive for download, returning it with its size.
pub async fn download(backup: &Backup) -> laravel::Result<(tokio::fs::File, u64)> {
    if backup.status != BackupStatus::Completed {
        return Err(BackupError::NotCompleted.into());
    }

    let settings = runtime::docker_settings().await?;
    let server = Server::find_or_fail(backup.server_id).await?;
    let file = tokio::fs::File::open(path(&settings, &server, backup)).await?;
    let size = file.metadata().await?.len();

    Ok((file, size))
}

/// Where a backup's archive lives on the host.
pub fn path(settings: &settings::Docker, server: &Server, backup: &Backup) -> PathBuf {
    directory(settings, server).join(format!("{}.tar.gz", backup.uuid))
}

pub fn directory(settings: &settings::Docker, server: &Server) -> PathBuf {
    runtime::absolute(&settings.backups_path).join(server.uuid.to_string())
}

#[derive(Queueable)]
pub struct CreateBackup {
    pub backup: Backup,
    #[serde(default)]
    pub ignored: Vec<String>,
}

#[job(name = "runtime.backups.create", timeout = 2.hours())]
impl CreateBackup {
    async fn handle(self) -> laravel::Result<()> {
        let mut backup = self.backup;

        match archive(&backup, self.ignored).await {
            Ok((size_bytes, checksum)) => {
                update!(backup {
                    status: BackupStatus::Completed,
                    size_bytes: size_bytes as i64,
                    checksum: Some(checksum),
                    completed_at: laravel::now(),
                })
                .await?;
            }
            Err(error) => {
                tracing::warn!(%error, backup = %backup.uuid, "a backup failed");
                mark_backup_failed(backup, &error).await?;
            }
        }

        Ok(())
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        mark_backup_failed(self.backup, error).await
    }
}

#[derive(Queueable)]
pub struct RestoreBackup {
    pub backup: Backup,
}

#[job(name = "runtime.backups.restore", timeout = 2.hours())]
impl RestoreBackup {
    async fn handle(self, docker: Inject<dyn Docker>) -> laravel::Result<()> {
        let mut backup = self.backup;
        let server = Server::find_or_fail(backup.server_id).await?;

        if let Err(error) = restore_files(&backup, &server, &*docker).await {
            tracing::warn!(%error, backup = %backup.uuid, "a restore failed");
            return mark_restore_failed(backup, &error).await;
        }

        update!(backup {
            restore_status: Some(RestoreStatus::Restored),
            restore_finished_at: Some(laravel::now()),
        })
        .await?;

        if backup.restart_after_restore {
            let server = Server::find_or_fail(server.id).await?;
            if let Err(error) = jobs::start(&server, &*docker).await {
                tracing::warn!(%error, server = %server.uuid, "a restored server didn't start again");
            }
        }

        Ok(())
    }

    /// Only reached when the job itself died, such as on a timeout...
    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        mark_restore_failed(self.backup, error).await
    }
}

/// Verifies the backup's checksum, stops the server, and replaces its files with the backup's.
async fn restore_files(backup: &Backup, server: &Server, docker: &dyn Docker) -> laravel::Result<()> {
    let settings = runtime::docker_settings().await?;
    let archive = path(&settings, server, backup);

    if !tokio::fs::try_exists(&archive).await? {
        return Err(BackupError::Missing.into());
    }

    if backup.checksum.as_deref() != Some(checksum(&archive).await?.as_str()) {
        return Err(BackupError::Corrupted.into());
    }

    jobs::stop(server, docker).await?;

    let data_dir = runtime::data_dir(&settings, server);
    jobs::prepare_data_dir(&data_dir, &settings, true).await?;

    let budget = disk::limit_bytes(server);
    let restored = server.clone();
    laravel::task::spawn_blocking(move || -> laravel::Result<u64> {
        let root = files::root(&restored, &settings)?;
        let file = std::fs::File::open(&archive)?;

        archives::extract(&root, Path::new(""), file, ArchiveKind::TarGz, budget)
            .map_err(|error| laravel::Error::msg(format!("The backup couldn't be unpacked: {error}.")))
    })
    .await??;

    disk::forget(server).await
}

/// Marks the backup's restore failed with the reason and tells the server's owner.
async fn mark_restore_failed(mut backup: Backup, error: &laravel::Error) -> laravel::Result<()> {
    let reason = failure_reason(error);

    update!(backup {
        restore_status: Some(RestoreStatus::Failed),
        restore_error: Some(reason.clone()),
        restore_finished_at: Some(laravel::now()),
    })
    .await?;

    let server = Server::find_or_fail(backup.server_id).await?;
    notification::to(&User::find_or_fail(server.user_id).await?)
        .send(RestoreFailedNotice {
            server_name: server.name.clone(),
            server_uuid: server.uuid.to_string(),
            backup_name: backup.name.clone(),
            reason,
        })
        .await?;

    Ok(())
}

/// Marks a backup failed with the reason and tells the server's owner.
async fn mark_backup_failed(mut backup: Backup, error: &laravel::Error) -> laravel::Result<()> {
    let reason = failure_reason(error);

    update!(backup {
        status: BackupStatus::Failed,
        error: Some(reason.clone()),
    })
    .await?;

    let server = Server::find_or_fail(backup.server_id).await?;
    notification::to(&User::find_or_fail(server.user_id).await?)
        .send(BackupFailedNotice {
            server_name: server.name.clone(),
            server_uuid: server.uuid.to_string(),
            backup_name: backup.name.clone(),
            reason,
        })
        .await?;

    Ok(())
}

/// A reason a customer can act on. The panel's own errors already read that way; anything else
/// (an io error, a Docker failure) is shown as it is, behind a plain lead-in...
fn failure_reason(error: &laravel::Error) -> String {
    if error.downcast_ref::<BackupError>().is_some() || error.downcast_ref::<RuntimeError>().is_some() {
        return error.to_string();
    }

    if let Some(io) = error.downcast_ref::<io::Error>() {
        return match io.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => "The host ran out of disk space.".into(),
            _ => format!("The files couldn't be read or written ({io})."),
        };
    }

    let message = error.to_string();
    if message.ends_with('.') {
        message
    } else {
        format!("{message}.")
    }
}

async fn archive(backup: &Backup, ignored: Vec<String>) -> laravel::Result<(u64, String)> {
    let server = Server::find_or_fail(backup.server_id).await?;
    let settings = runtime::docker_settings().await?;
    let target = path(&settings, &server, backup);
    let partial = target.with_extension("partial");

    tokio::fs::create_dir_all(directory(&settings, &server)).await?;

    let written = {
        let partial = partial.clone();
        laravel::task::spawn_blocking(move || -> laravel::Result<String> {
            let root = files::root(&server, &settings)?;
            let names = root
                .entries()?
                .map(|entry| Ok(PathBuf::from(entry?.file_name())))
                .collect::<io::Result<Vec<_>>>()?;
            let mut output = Hashing::new(io::BufWriter::new(std::fs::File::create(&partial)?));
            let ignored = |path: &Path| is_ignored(&ignored, path);

            archives::write_tar_gz(&root, &names, &mut output, &ignored, u64::MAX)
                .map_err(|error| laravel::Error::msg(error.to_string()))?;

            output.flush()?;

            Ok(output.hex())
        })
        .await?
    };

    let checksum = match written {
        Ok(checksum) => checksum,
        Err(error) => {
            tokio::fs::remove_file(&partial).await.ok();
            return Err(error);
        }
    };

    tokio::fs::rename(&partial, &target).await?;
    let size = tokio::fs::metadata(&target).await?.len();

    Ok((size, checksum))
}

fn is_ignored(patterns: &[String], path: &Path) -> bool {
    let path = path.to_string_lossy();

    patterns
        .iter()
        .map(|pattern| pattern.trim().trim_matches('/'))
        .any(|pattern| {
            if let Some(extension) = pattern.strip_prefix("*.") {
                path.rsplit('/')
                    .next()
                    .is_some_and(|name| name.ends_with(&format!(".{extension}")))
            } else {
                !pattern.is_empty() && (path == pattern || path.starts_with(&format!("{pattern}/")))
            }
        })
}

async fn checksum(path: &Path) -> laravel::Result<String> {
    let path = path.to_owned();

    laravel::task::spawn_blocking(move || -> laravel::Result<String> {
        let mut hasher = Hashing::new(io::sink());
        io::copy(&mut std::fs::File::open(path)?, &mut hasher)?;

        Ok(hasher.hex())
    })
    .await?
}

/// A writer that hashes what passes through it.
struct Hashing<W> {
    inner: W,
    hasher: Sha256,
}

impl<W: Write> Hashing<W> {
    fn new(inner: W) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
        }
    }

    fn hex(&self) -> String {
        hex::encode(self.hasher.clone().finalize())
    }
}

impl<W: Write> Write for Hashing<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buf)?;
        self.hasher.update(&buf[..written]);

        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
