//! Reading and writing `.tar.gz` and `.zip` archives inside a sandboxed directory. Extraction only
//! creates plain files and directories under the destination: entries with absolute paths or `..`
//! are rejected, links and device files are skipped, modes aren't restored (no setuid bits), and
//! writing stops once the byte or entry budget runs out. Every path goes through `cap_std`, so even
//! a symlink a game planted in the data directory can't redirect a write outside it.

use std::io::{self, Read, Seek, Write};
use std::path::{Component, Path, PathBuf};

use cap_std::fs::Dir;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

const MAX_ENTRIES: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveKind {
    TarGz,
    Zip,
}

impl ArchiveKind {
    pub fn of(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_string_lossy().to_lowercase();

        if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
            Some(Self::TarGz)
        } else if name.ends_with(".zip") {
            Some(Self::Zip)
        } else {
            None
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("the archive is larger than the space left")]
    TooLarge,
    #[error("the archive has more than {MAX_ENTRIES} entries")]
    TooManyEntries,
    #[error("the archive entry `{0}` points outside its folder")]
    UnsafePath(String),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Writes the named entries of `root` (files and directories, recursively) as a gzipped tar,
/// skipping symlinks and anything `ignored` matches. Returns the uncompressed bytes archived.
pub fn write_tar_gz(
    root: &Dir,
    names: &[PathBuf],
    output: impl Write,
    ignored: &dyn Fn(&Path) -> bool,
    budget: u64,
) -> Result<u64, ArchiveError> {
    let mut builder = tar::Builder::new(GzEncoder::new(output, Compression::default()));
    let mut written = 0;

    for name in names {
        append(root, name, &mut builder, ignored, &mut written, budget)?;
    }

    builder.into_inner()?.finish()?.flush()?;

    Ok(written)
}

/// Extracts an archive into `destination` (relative to `root`), returning the bytes written.
pub fn extract(
    root: &Dir,
    destination: &Path,
    archive: std::fs::File,
    kind: ArchiveKind,
    budget: u64,
) -> Result<u64, ArchiveError> {
    match kind {
        ArchiveKind::TarGz => extract_tar(root, destination, GzDecoder::new(archive), budget),
        ArchiveKind::Zip => extract_zip(root, destination, archive, budget),
    }
}

/// The archive path of an entry, or `None` when it would land outside the destination.
pub fn safe_path(raw: &Path) -> Option<PathBuf> {
    let mut path = PathBuf::new();

    for component in raw.components() {
        match component {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }

    (!path.as_os_str().is_empty()).then_some(path)
}

fn append<W: Write>(
    root: &Dir,
    path: &Path,
    builder: &mut tar::Builder<W>,
    ignored: &dyn Fn(&Path) -> bool,
    written: &mut u64,
    budget: u64,
) -> Result<(), ArchiveError> {
    if ignored(path) {
        return Ok(());
    }

    let metadata = root.symlink_metadata(path)?;
    let mut header = tar::Header::new_gnu();
    header.set_mtime(
        metadata
            .modified()
            .ok()
            .and_then(|modified| modified.into_std().duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_secs()),
    );

    if metadata.is_dir() {
        header.set_entry_type(tar::EntryType::Directory);
        header.set_mode(0o755);
        header.set_size(0);
        builder.append_data(&mut header, path, io::empty())?;

        for entry in root.read_dir(path)? {
            append(root, &path.join(entry?.file_name()), builder, ignored, written, budget)?;
        }
    } else if metadata.is_file() {
        *written += metadata.len();
        if *written > budget {
            return Err(ArchiveError::TooLarge);
        }

        header.set_entry_type(tar::EntryType::Regular);
        header.set_mode(0o644);
        header.set_size(metadata.len());
        builder.append_data(&mut header, path, root.open(path)?.into_std())?;
    }

    Ok(())
}

fn extract_tar(root: &Dir, destination: &Path, reader: impl Read, budget: u64) -> Result<u64, ArchiveError> {
    let mut archive = tar::Archive::new(reader);
    let mut written = 0;

    for (index, entry) in archive.entries()?.enumerate() {
        if index >= MAX_ENTRIES {
            return Err(ArchiveError::TooManyEntries);
        }

        let mut entry = entry?;
        let raw = entry.path()?.into_owned();
        let path = safe_path(&raw).ok_or_else(|| ArchiveError::UnsafePath(raw.display().to_string()))?;
        let target = destination.join(&path);

        match entry.header().entry_type() {
            tar::EntryType::Directory => root.create_dir_all(&target)?,
            tar::EntryType::Regular | tar::EntryType::Continuous => {
                written += write_file(root, &target, &mut entry, budget - written)?;
            }
            _ => {}
        }
    }

    Ok(written)
}

fn extract_zip(root: &Dir, destination: &Path, reader: impl Read + Seek, budget: u64) -> Result<u64, ArchiveError> {
    let mut archive = zip::ZipArchive::new(reader).map_err(zip_error)?;
    let mut written = 0;

    if archive.len() > MAX_ENTRIES {
        return Err(ArchiveError::TooManyEntries);
    }

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(zip_error)?;
        let raw = PathBuf::from(entry.name().map(|name| name.into_owned()).unwrap_or_default());
        let path = entry
            .enclosed_name()
            .as_deref()
            .and_then(safe_path)
            .ok_or_else(|| ArchiveError::UnsafePath(raw.display().to_string()))?;
        let target = destination.join(&path);

        if entry.is_dir() {
            root.create_dir_all(&target)?;
        } else if entry.is_file() && !entry.is_symlink() {
            written += write_file(root, &target, &mut entry, budget - written)?;
        }
    }

    Ok(written)
}

/// Writes at most `budget` bytes from `reader` to a new file, failing (and removing the partial
/// file) if there is more.
fn write_file(root: &Dir, target: &Path, reader: &mut impl Read, budget: u64) -> Result<u64, ArchiveError> {
    if let Some(parent) = target.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        root.create_dir_all(parent)?;
    }

    if root
        .symlink_metadata(target)
        .is_ok_and(|metadata| metadata.file_type().is_symlink())
    {
        root.remove_file(target)?;
    }

    let mut file = root.create(target)?;
    let copied = io::copy(&mut reader.take(budget + 1), &mut file)?;

    if copied > budget {
        drop(file);
        root.remove_file(target).ok();
        return Err(ArchiveError::TooLarge);
    }

    Ok(copied)
}

fn zip_error(error: zip::result::ZipError) -> ArchiveError {
    match error {
        zip::result::ZipError::Io(error) => ArchiveError::Io(error),
        error => ArchiveError::Io(io::Error::new(io::ErrorKind::InvalidData, error.to_string())),
    }
}
