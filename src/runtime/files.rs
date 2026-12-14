//! The file manager behind a server's Files tab. Every operation opens the server's data
//! directory as a `cap_std::fs::Dir` and works relative to it, so `..`, absolute paths, and
//! symlinks (including ones a game creates while running) can never reach a file outside it.
//! Writes respect the server's disk limit.

use std::io;
use std::path::{Component, Path, PathBuf};

use cap_std::ambient_authority;
use cap_std::fs::{Dir, PermissionsExt};
use laravel::errors::Status;
use laravel::time::Timestamp;
use serde::Serialize;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};

use crate::models::Server;
use crate::runtime::archives::{self, ArchiveError, ArchiveKind};
use crate::runtime::{self, RuntimeError, backups, disk};

/// Files larger than this are downloaded rather than opened in the editor.
pub const EDITOR_LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Debug, thiserror::Error, Status)]
pub enum FileError {
    #[error("That file or folder doesn't exist.")]
    #[status(404)]
    NotFound,

    #[error("That path is outside the server's files.")]
    #[status(422)]
    OutsideRoot,

    #[error("The game owns that file, so the panel can't change it.")]
    #[status(403)]
    PermissionDenied,

    #[error("That name isn't allowed.")]
    #[status(422)]
    InvalidName,

    #[error("Something with that name already exists.")]
    #[status(409)]
    AlreadyExists,

    #[error("A folder with that name already exists.")]
    #[status(422)]
    DirectoryExists,

    #[error("That file is too large to open here. Download it instead.")]
    #[status(413)]
    TooLarge,

    #[error("There isn't enough disk space left on this server.")]
    #[status(409)]
    DiskFull,

    #[error("Only .zip, .tar.gz, and .tgz archives can be extracted.")]
    #[status(422)]
    UnsupportedArchive,

    #[error("The archive contains a file outside its folder, so it wasn't extracted.")]
    #[status(422)]
    UnsafeArchive,

    #[error("The archive has too many files.")]
    #[status(422)]
    TooManyEntries,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub name: String,
    /// Relative to the server's root, with `/` separators.
    pub path: String,
    pub kind: EntryKind,
    pub size: u64,
    pub mode: u32,
    pub modified_at: Option<Timestamp>,
}

/// A directory's entries, folders first, then by name.
pub async fn list(server: &Server, directory: &str) -> laravel::Result<Vec<Entry>> {
    let directory = relative(directory, true)?;

    sandboxed(server, move |root| {
        let mut entries = Vec::new();

        let listed = if directory.as_os_str().is_empty() {
            Path::new(".")
        } else {
            &directory
        };

        for entry in root.read_dir(listed)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let metadata = root.symlink_metadata(directory.join(&name))?;
            let kind = if metadata.file_type().is_symlink() {
                EntryKind::Symlink
            } else if metadata.is_dir() {
                EntryKind::Directory
            } else {
                EntryKind::File
            };

            entries.push(Entry {
                path: slashed(&directory.join(&name)),
                name,
                kind,
                size: if kind == EntryKind::File { metadata.len() } else { 0 },
                mode: metadata.permissions().mode() & 0o7777,
                modified_at: metadata
                    .modified()
                    .ok()
                    .and_then(|modified| Timestamp::try_from(modified.into_std()).ok()),
            });
        }

        entries.sort_by(|a, b| {
            (a.kind != EntryKind::Directory, a.name.to_lowercase())
                .cmp(&(b.kind != EntryKind::Directory, b.name.to_lowercase()))
        });

        Ok(entries)
    })
    .await
}

/// A file's contents, refusing files over `max_bytes`.
pub async fn read(server: &Server, path: &str, max_bytes: u64) -> laravel::Result<Vec<u8>> {
    let path = relative(path, false)?;

    sandboxed(server, move |root| {
        let file = root.open(&path)?;
        let metadata = file.metadata()?;

        if !metadata.is_file() {
            return Err(FileError::NotFound.into());
        }

        if metadata.len() > max_bytes {
            return Err(FileError::TooLarge.into());
        }

        let mut contents = Vec::with_capacity(metadata.len() as usize);
        io::Read::read_to_end(&mut io::Read::take(file.into_std(), max_bytes + 1), &mut contents)?;

        if contents.len() as u64 > max_bytes {
            return Err(FileError::TooLarge.into());
        }

        Ok(contents)
    })
    .await
}

/// Creates or replaces a file.
pub async fn write(server: &Server, path: &str, contents: Vec<u8>) -> laravel::Result<()> {
    backups::guard_restoring(server).await?;
    let path = relative(path, false)?;
    let remaining = disk::remaining(server).await?;

    sandboxed(server, move |root| {
        let existing = root.metadata(&path).map_or(0, |metadata| metadata.len());

        if contents.len() as u64 > remaining + existing {
            return Err(FileError::DiskFull.into());
        }

        ensure_parent(root, &path)?;
        root.write(&path, &contents)?;

        Ok(())
    })
    .await?;

    disk::forget(server).await
}

/// Creates a file, refusing to replace one that exists.
pub async fn create(server: &Server, path: &str, contents: Vec<u8>) -> laravel::Result<()> {
    let checked = relative(path, false)?;

    let exists = sandboxed(server, move |root| Ok(root.symlink_metadata(&checked).is_ok())).await?;
    if exists {
        return Err(FileError::AlreadyExists.into());
    }

    write(server, path, contents).await
}

/// Creates a folder, and any missing folders above it. An existing name is refused.
pub async fn create_directory(server: &Server, path: &str) -> laravel::Result<()> {
    backups::guard_restoring(server).await?;
    let path = relative(path, false)?;

    sandboxed(server, move |root| match root.symlink_metadata(&path) {
        Ok(metadata) if metadata.is_dir() => Err(FileError::DirectoryExists.into()),
        Ok(_) => Err(FileError::AlreadyExists.into()),
        Err(_) => Ok(root.create_dir_all(&path)?),
    })
    .await
}

/// Renames or moves a file or folder within the server's files.
pub async fn rename(server: &Server, from: &str, to: &str) -> laravel::Result<()> {
    backups::guard_restoring(server).await?;
    let from = relative(from, false)?;
    let to = relative(to, false)?;

    sandboxed(server, move |root| {
        if root.symlink_metadata(&to).is_ok() {
            return Err(FileError::AlreadyExists.into());
        }

        ensure_parent(root, &to)?;
        root.rename(&from, root, &to)?;

        Ok(())
    })
    .await
}

/// Deletes files and folders. A symlink is removed itself, never what it points to.
pub async fn delete(server: &Server, paths: &[String]) -> laravel::Result<()> {
    backups::guard_restoring(server).await?;
    let paths = paths
        .iter()
        .map(|path| relative(path, false))
        .collect::<laravel::Result<Vec<_>>>()?;

    sandboxed(server, move |root| {
        for path in &paths {
            let metadata = root.symlink_metadata(path)?;

            if metadata.is_dir() {
                root.remove_dir_all(path)?;
            } else {
                root.remove_file(path)?;
            }
        }

        Ok(())
    })
    .await?;

    disk::forget(server).await
}

/// Streams an upload into `directory/name`, stopping at `max_bytes` or the disk limit. The file
/// appears only once it's complete.
pub async fn upload(
    server: &Server,
    directory: &str,
    name: &str,
    mut source: impl AsyncRead + Unpin + Send,
    max_bytes: u64,
) -> laravel::Result<u64> {
    backups::guard_restoring(server).await?;
    let target = relative(directory, true)?.join(file_name(name)?);
    let budget = max_bytes.min(disk::remaining(server).await?);
    let partial = target.with_file_name(format!(".upload-{}", laravel::str::uuid()));

    let file = {
        let partial = partial.clone();
        sandboxed(server, move |root| {
            ensure_parent(root, &partial)?;
            Ok(root.create(&partial)?.into_std())
        })
        .await?
    };
    let mut file = tokio::fs::File::from_std(file);

    let copied = tokio::io::copy(&mut (&mut source).take(budget + 1), &mut file).await;
    let finished = file.flush().await;
    drop(file);

    let outcome = match (copied, finished) {
        (Ok(copied), Ok(())) if copied <= budget => Ok(copied),
        (Ok(_), Ok(())) if budget < max_bytes => Err(FileError::DiskFull.into()),
        (Ok(_), Ok(())) => Err(FileError::TooLarge.into()),
        (Err(error), _) | (_, Err(error)) => Err(error.into()),
    };

    let copied = sandboxed(server, move |root| match outcome {
        Ok(copied) => {
            root.rename(&partial, root, &target)?;
            Ok(copied)
        }
        Err(error) => {
            root.remove_file(&partial).ok();
            Err(error)
        }
    })
    .await?;

    disk::forget(server).await?;

    Ok(copied)
}

/// Opens a file for download, returning it with its size.
pub async fn download(server: &Server, path: &str) -> laravel::Result<(tokio::fs::File, u64)> {
    let path = relative(path, false)?;

    let (file, size) = sandboxed(server, move |root| {
        let file = root.open(&path)?;
        let metadata = file.metadata()?;

        if !metadata.is_file() {
            return Err(FileError::NotFound.into());
        }

        Ok((file.into_std(), metadata.len()))
    })
    .await?;

    Ok((tokio::fs::File::from_std(file), size))
}

/// Archives entries of a folder into a new `.tar.gz` in that folder, returning its path. Entries
/// are stored relative to the folder, so the archive extracts back in place.
pub async fn compress(server: &Server, directory: &str, names: &[String]) -> laravel::Result<String> {
    backups::guard_restoring(server).await?;
    let directory = relative(directory, true)?;
    let sources = names
        .iter()
        .map(|name| file_name(name))
        .collect::<laravel::Result<Vec<_>>>()?;
    let budget = disk::remaining(server).await?;
    let stamp = laravel::now().strftime("%Y-%m-%d-%H%M%S").to_string();

    let archive = sandboxed(server, move |root| {
        let folder = if directory.as_os_str().is_empty() {
            root.try_clone()?
        } else {
            root.open_dir(&directory)?
        };
        let name = (1..)
            .map(|attempt| match attempt {
                1 => format!("archive-{stamp}.tar.gz"),
                _ => format!("archive-{stamp}-{attempt}.tar.gz"),
            })
            .find(|name| folder.symlink_metadata(name).is_err())
            .unwrap_or_default();
        let output = folder.create(&name)?;
        let written = archives::write_tar_gz(
            &folder,
            &sources,
            io::BufWriter::new(output.into_std()),
            &|_| false,
            budget,
        );

        if let Err(error) = written {
            folder.remove_file(&name).ok();
            return Err(archive_error(error));
        }

        if folder.metadata(&name)?.len() > budget {
            folder.remove_file(&name).ok();
            return Err(FileError::DiskFull.into());
        }

        Ok(slashed(&directory.join(name)))
    })
    .await;

    disk::forget(server).await?;

    archive
}

/// Extracts a `.zip` or `.tar.gz` into a folder, within the server's remaining disk space.
pub async fn extract(server: &Server, archive: &str, destination: &str) -> laravel::Result<u64> {
    backups::guard_restoring(server).await?;
    let archive = relative(archive, false)?;
    let destination = relative(destination, true)?;
    let kind = ArchiveKind::of(&archive).ok_or(FileError::UnsupportedArchive)?;
    let budget = disk::remaining(server).await?;

    let extracted = sandboxed(server, move |root| {
        let file = root.open(&archive)?.into_std();
        root.create_dir_all(&destination)?;

        archives::extract(root, &destination, file, kind, budget).map_err(archive_error)
    })
    .await;

    disk::forget(server).await?;

    extracted
}

/// Opens the server's data directory as the sandbox root.
pub fn root(server: &Server, settings: &crate::settings::Docker) -> laravel::Result<Dir> {
    let path = runtime::data_dir(settings, server);

    Dir::open_ambient_dir(&path, ambient_authority()).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => RuntimeError::NotInstalled.into(),
        _ => laravel::Error::from(error),
    })
}

/// Turns a user-supplied path into one relative to the server's root. `..` and NUL bytes are
/// refused outright; `cap_std` enforces the rest when the path is used.
pub fn relative(path: &str, allow_root: bool) -> laravel::Result<PathBuf> {
    if path.contains('\0') {
        return Err(FileError::InvalidName.into());
    }

    let mut relative = PathBuf::new();

    for component in Path::new(path.trim()).components() {
        match component {
            Component::Normal(part) => relative.push(part),
            Component::RootDir | Component::CurDir => {}
            Component::ParentDir | Component::Prefix(_) => return Err(FileError::OutsideRoot.into()),
        }
    }

    if relative.as_os_str().is_empty() && !allow_root {
        return Err(FileError::InvalidName.into());
    }

    Ok(relative)
}

/// A user-supplied folder path as the file manager shows it: relative, with `/` separators.
pub fn normalized(path: &str) -> laravel::Result<String> {
    Ok(slashed(&relative(path, true)?))
}

fn file_name(name: &str) -> laravel::Result<PathBuf> {
    let name = name.trim();
    let plain = !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0']);

    if plain {
        Ok(PathBuf::from(name))
    } else {
        Err(FileError::InvalidName.into())
    }
}

fn ensure_parent(root: &Dir, path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => root.create_dir_all(parent),
        _ => Ok(()),
    }
}

fn slashed(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

async fn sandboxed<T: Send + 'static>(
    server: &Server,
    operation: impl FnOnce(&Dir) -> laravel::Result<T> + Send + 'static,
) -> laravel::Result<T> {
    let settings = runtime::docker_settings().await?;
    let server = server.clone();

    laravel::task::spawn_blocking(move || {
        let root = root(&server, &settings)?;

        operation(&root).map_err(file_error)
    })
    .await?
}

/// Maps io errors to messages customers understand. `cap_std` reports an escape attempt as
/// `PermissionDenied` with "a path led outside of the filesystem"...
fn file_error(error: laravel::Error) -> laravel::Error {
    let Some(io) = error.downcast_ref::<io::Error>() else {
        return error;
    };

    match io.kind() {
        io::ErrorKind::NotFound => FileError::NotFound.into(),
        io::ErrorKind::AlreadyExists | io::ErrorKind::DirectoryNotEmpty => FileError::AlreadyExists.into(),
        io::ErrorKind::PermissionDenied if io.to_string().contains("outside") => FileError::OutsideRoot.into(),
        io::ErrorKind::PermissionDenied => FileError::PermissionDenied.into(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => FileError::DiskFull.into(),
        _ => error,
    }
}

fn archive_error(error: ArchiveError) -> laravel::Error {
    match error {
        ArchiveError::TooLarge => FileError::DiskFull.into(),
        ArchiveError::TooManyEntries => FileError::TooManyEntries.into(),
        ArchiveError::UnsafePath(_) => FileError::UnsafeArchive.into(),
        ArchiveError::Io(error) => file_error(error.into()),
    }
}
