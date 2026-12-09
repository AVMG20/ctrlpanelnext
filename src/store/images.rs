use laravel::http::UploadedFile;
use laravel::storage;

/// Applies an image field from an admin form to the path stored for it on the `public` disk: a
/// new upload replaces the current file, and `remove` clears it. Replaced uploads are deleted.
pub async fn replace(
    current: Option<String>,
    upload: Option<UploadedFile>,
    remove: bool,
    directory: &str,
) -> laravel::Result<Option<String>> {
    if upload.is_none() && !remove {
        return Ok(current);
    }

    delete(current.as_deref()).await?;

    match upload {
        Some(upload) => Ok(Some(upload.store(directory).disk("public").await?)),
        None => Ok(None),
    }
}

/// Deletes an uploaded image that belonged to a deleted record. Bundled art stays.
pub async fn delete(path: Option<&str>) -> laravel::Result<()> {
    if let Some(path) = path.filter(|path| !is_bundled(path)) {
        storage::disk("public")?.delete(path).await?;
    }

    Ok(())
}

/// Whether an image path points at art shipped in `public/`, such as the demo catalog's game art,
/// rather than an upload on the `public` disk.
pub fn is_bundled(path: &str) -> bool {
    path.starts_with('/')
}
