use laravel::http::UploadedFile;
use laravel::storage;

/// Applies an image field from an admin form to the path stored for it on the `public` disk: a
/// new upload replaces the current file, and `remove` clears it. Replaced files are deleted.
pub async fn replace(
    current: Option<String>,
    upload: Option<UploadedFile>,
    remove: bool,
    directory: &str,
) -> laravel::Result<Option<String>> {
    if upload.is_none() && !remove {
        return Ok(current);
    }

    if let Some(path) = &current {
        storage::disk("public")?.delete(path).await?;
    }

    match upload {
        Some(upload) => Ok(Some(upload.store(directory).disk("public").await?)),
        None => Ok(None),
    }
}

/// Deletes an image that belonged to a deleted record.
pub async fn delete(path: Option<&str>) -> laravel::Result<()> {
    if let Some(path) = path {
        storage::disk("public")?.delete(path).await?;
    }

    Ok(())
}
