//! The server's file manager. Every path is checked by `runtime::files`, which confines it to
//! the server's data directory. Changes answer JSON so the page can stay put and reload its
//! listing; `directories`, `moves`, `uploads`, `downloads`, `archives`, and `extractions` are
//! the operations that don't fit these verbs.

pub mod archives;
pub mod directories;
pub mod downloads;
pub mod extractions;
pub mod moves;
pub mod uploads;

use laravel::inertia::Page;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::servers;
use crate::models::{Server, ServerPolicy, User};
use crate::runtime::files::{self, Entry, FileError};
use crate::runtime::{RuntimeError, backups, disk};

#[laravel::query]
pub struct Location {
    #[default]
    pub directory: String,
}

#[laravel::query]
pub struct FilePath {
    pub path: String,
}

#[laravel::input]
#[validate(authorize(ServerPolicy::update, route("server")))]
pub struct NewFile {
    #[validate(required, max_length(4096))]
    pub path: String,
}

#[laravel::input]
#[validate(authorize(ServerPolicy::update, route("server")))]
pub struct Selection {
    #[validate(required, max_items(500), each(required, max_length(4096)))]
    pub paths: Vec<String>,
}

pub async fn index(
    user: Authenticated<User>,
    server: Server,
    Query(location): Query<Location>,
) -> laravel::Result<Page> {
    let (directory, entries, problem) = match listing(&server, &location.directory).await {
        Ok((directory, entries)) => (directory, entries, None),
        Err(error) if is_expected(&error) => (String::new(), Vec::new(), Some(error.to_string())),
        Err(error) => return Err(error),
    };
    let disk = DiskUsage::of(&server).await?;
    let restoring = backups::is_restoring(&server).await?;

    Ok(servers::render(&user, server, "Server/Files")
        .await?
        .with("directory", directory)
        .with("entries", entries)
        .with("problem", problem)
        .with("disk", disk)
        .with("restoring", restoring)
        .with("limits", Limits::default()))
}

/// The text editor. Files too large or not text are shown as such, with a download link.
pub async fn edit(user: Authenticated<User>, server: Server, Query(file): Query<FilePath>) -> laravel::Result<Page> {
    user.authorize(ServerPolicy::view, &server).await?;

    let path = files::normalized(&file.path)?;
    let document = match files::read(&server, &path, files::EDITOR_LIMIT).await {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) if !text.contains('\0') => Document::Text(text),
            _ => Document::Binary,
        },
        Err(error) if matches!(error.downcast_ref::<FileError>(), Some(FileError::TooLarge)) => Document::TooLarge,
        Err(error) => return Err(error),
    };

    let restoring = backups::is_restoring(&server).await?;

    Ok(servers::render(&user, server, "Server/FileEditor")
        .await?
        .with("path", path)
        .with("restoring", restoring)
        .with("document", document)
        .with("limits", Limits::default()))
}

pub async fn store(server: Server, Valid(input): Valid<NewFile>) -> laravel::Result<StatusCode> {
    files::create(&server, &input.path, Vec::new()).await?;

    Ok(StatusCode::CREATED)
}

/// Saves the editor's contents, sent as the raw body so they're written byte for byte (form
/// input would be trimmed).
pub async fn update(
    user: Authenticated<User>,
    server: Server,
    Query(file): Query<FilePath>,
    request: Request,
) -> laravel::Result<StatusCode> {
    user.authorize(ServerPolicy::update, &server).await?;

    let contents = request.content().map(|body| body.to_vec()).unwrap_or_default();
    if contents.len() as u64 > files::EDITOR_LIMIT {
        return Err(FileError::TooLarge.into());
    }

    files::write(&server, &file.path, contents).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn destroy(server: Server, Valid(input): Valid<Selection>) -> laravel::Result<StatusCode> {
    files::delete(&server, &input.paths).await?;

    Ok(StatusCode::NO_CONTENT)
}

async fn listing(server: &Server, directory: &str) -> laravel::Result<(String, Vec<Entry>)> {
    let directory = files::normalized(directory)?;
    let entries = files::list(server, &directory).await?;

    Ok((directory, entries))
}

/// Errors the page explains in place rather than as an error page: a missing folder, or a server
/// whose files don't exist yet.
fn is_expected(error: &laravel::Error) -> bool {
    error.downcast_ref::<FileError>().is_some()
        || matches!(error.downcast_ref::<RuntimeError>(), Some(RuntimeError::NotInstalled))
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "text", rename_all = "snake_case")]
enum Document {
    Text(String),
    Binary,
    TooLarge,
}

#[derive(Serialize)]
struct DiskUsage {
    used_bytes: u64,
    limit_bytes: u64,
}

impl DiskUsage {
    async fn of(server: &Server) -> laravel::Result<Self> {
        Ok(Self {
            used_bytes: disk::current_usage(server).await?,
            limit_bytes: disk::limit_bytes(server),
        })
    }
}

/// The sizes the browser checks before sending a request the server would refuse.
#[derive(Serialize)]
struct Limits {
    editor_bytes: u64,
    upload_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            editor_bytes: files::EDITOR_LIMIT,
            upload_bytes: uploads::MAX_BYTES,
        }
    }
}
