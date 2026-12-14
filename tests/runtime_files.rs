mod support;

use std::io::Write;
use std::path::PathBuf;

use app::models::{Server, Setting};
use app::runtime::files::{self, EntryKind, FileError};
use app::runtime::{self};
use app::settings;
use laravel::model::update;
use laravel::testing::prelude::*;

/// A server with an empty data directory, plus the scratch directory outside it.
async fn server_with_files() -> laravel::Result<(Server, PathBuf, PathBuf)> {
    let scratch = support::scratch_storage().await?;
    let server = support::installable_server().await?;
    let settings = Setting::get::<settings::Docker>().await?;
    let root = runtime::data_dir(&settings, &server);
    std::fs::create_dir_all(&root)?;

    Ok((server, root, scratch))
}

fn file_error(result: laravel::Result<impl std::fmt::Debug>) -> FileError {
    let error = result.expect_err("the operation should fail");
    match error.downcast_ref::<FileError>() {
        Some(FileError::NotFound) => FileError::NotFound,
        Some(FileError::OutsideRoot) => FileError::OutsideRoot,
        Some(FileError::DiskFull) => FileError::DiskFull,
        Some(FileError::TooLarge) => FileError::TooLarge,
        Some(FileError::AlreadyExists) => FileError::AlreadyExists,
        Some(FileError::UnsafeArchive) => FileError::UnsafeArchive,
        Some(FileError::InvalidName) => FileError::InvalidName,
        other => panic!("unexpected error: {other:?} ({error})"),
    }
}

#[laravel::test]
async fn files_are_listed_folders_first(_app: Application) -> laravel::Result<()> {
    let (server, root, _) = server_with_files().await?;
    std::fs::write(root.join("server.properties"), "motd=hi")?;
    std::fs::create_dir(root.join("world"))?;
    std::os::unix::fs::symlink("server.properties", root.join("link"))?;

    let entries = files::list(&server, "/").await?;

    let names: Vec<_> = entries.iter().map(|entry| (entry.name.as_str(), entry.kind)).collect();
    assert_eq!(
        names,
        [
            ("world", EntryKind::Directory),
            ("link", EntryKind::Symlink),
            ("server.properties", EntryKind::File),
        ]
    );
    assert_eq!(entries[2].size, 7);

    Ok(())
}

#[laravel::test]
async fn parent_paths_cannot_leave_the_servers_files(_app: Application) -> laravel::Result<()> {
    let (server, _, scratch) = server_with_files().await?;
    std::fs::write(scratch.join("secret.txt"), "top secret")?;

    for path in ["../secret.txt", "../../secret.txt", "world/../../secret.txt"] {
        assert!(matches!(
            file_error(files::read(&server, path, 1024).await),
            FileError::OutsideRoot
        ));
        assert!(matches!(
            file_error(files::write(&server, path, b"x".to_vec()).await),
            FileError::OutsideRoot
        ));
    }

    assert!(matches!(
        file_error(files::read(&server, "/etc/passwd", 1024).await),
        FileError::NotFound
    ));
    assert!(matches!(
        file_error(files::list(&server, "..").await),
        FileError::OutsideRoot
    ));
    assert_eq!(std::fs::read_to_string(scratch.join("secret.txt"))?, "top secret");

    Ok(())
}

#[laravel::test]
async fn symlinks_cannot_reach_outside_the_servers_files(_app: Application) -> laravel::Result<()> {
    let (server, root, scratch) = server_with_files().await?;
    std::fs::write(scratch.join("secret.txt"), "top secret")?;
    std::os::unix::fs::symlink(&scratch, root.join("escape"))?;
    std::os::unix::fs::symlink(scratch.join("secret.txt"), root.join("secret"))?;
    std::os::unix::fs::symlink("../../secret.txt", root.join("relative"))?;

    for path in ["escape/secret.txt", "secret", "relative"] {
        assert!(
            matches!(
                file_error(files::read(&server, path, 1024).await),
                FileError::OutsideRoot
            ),
            "{path}"
        );
    }

    assert!(
        files::write(&server, "escape/planted.txt", b"x".to_vec())
            .await
            .is_err()
    );
    assert!(files::write(&server, "secret", b"overwritten".to_vec()).await.is_err());
    assert!(files::list(&server, "escape").await.is_err());
    assert!(files::download(&server, "secret").await.is_err());
    assert!(files::rename(&server, "nothing", "escape/moved").await.is_err());
    assert!(!scratch.join("planted.txt").exists());
    assert_eq!(std::fs::read_to_string(scratch.join("secret.txt"))?, "top secret");

    files::delete(&server, &["secret".to_owned(), "escape".to_owned()]).await?;
    assert!(
        scratch.join("secret.txt").exists(),
        "deleting a link never deletes its target"
    );
    assert!(!root.join("secret").exists());

    Ok(())
}

#[laravel::test]
async fn symlinks_inside_the_servers_files_work(_app: Application) -> laravel::Result<()> {
    let (server, root, _) = server_with_files().await?;
    std::fs::create_dir(root.join("config"))?;
    std::fs::write(root.join("config/game.ini"), "pvp=true")?;
    std::os::unix::fs::symlink("config/game.ini", root.join("game.ini"))?;

    assert_eq!(files::read(&server, "game.ini", 1024).await?, b"pvp=true");

    Ok(())
}

#[laravel::test]
async fn writes_and_reads_respect_their_limits(_app: Application) -> laravel::Result<()> {
    let (mut server, root, _) = server_with_files().await?;
    let mut limits = server.limits;
    limits.disk_mb = 1;
    update!(server { limits: limits }).await?;

    files::write(&server, "plugins/config.yml", b"enabled: true".to_vec()).await?;
    assert_eq!(
        std::fs::read_to_string(root.join("plugins/config.yml"))?,
        "enabled: true"
    );

    let too_big = vec![0_u8; 2 * 1024 * 1024];
    assert!(matches!(
        file_error(files::write(&server, "world.dat", too_big).await),
        FileError::DiskFull
    ));

    std::fs::write(root.join("big.log"), vec![b'x'; 2048])?;
    assert!(matches!(
        file_error(files::read(&server, "big.log", 1024).await),
        FileError::TooLarge
    ));

    Ok(())
}

#[laravel::test]
async fn uploads_stream_in_within_the_limit(_app: Application) -> laravel::Result<()> {
    let (server, root, _) = server_with_files().await?;

    let written = files::upload(&server, "plugins", "map.jar", &b"jar bytes"[..], 1024).await?;
    assert_eq!(written, 9);
    assert_eq!(std::fs::read(root.join("plugins/map.jar"))?, b"jar bytes");

    let too_big = vec![1_u8; 4096];
    assert!(matches!(
        file_error(files::upload(&server, "plugins", "huge.jar", &too_big[..], 1024).await),
        FileError::TooLarge
    ));
    let leftovers: Vec<_> = std::fs::read_dir(root.join("plugins"))?
        .flatten()
        .map(|entry| entry.file_name())
        .collect();
    assert_eq!(leftovers, ["map.jar"]);

    for name in ["../evil.jar", "a/b.jar", "..", ""] {
        assert!(matches!(
            file_error(files::upload(&server, "plugins", name, &b"x"[..], 1024).await),
            FileError::InvalidName
        ));
    }

    Ok(())
}

#[laravel::test]
async fn renaming_never_overwrites(_app: Application) -> laravel::Result<()> {
    let (server, root, _) = server_with_files().await?;
    std::fs::write(root.join("a.txt"), "a")?;
    std::fs::write(root.join("b.txt"), "b")?;

    assert!(matches!(
        file_error(files::rename(&server, "a.txt", "b.txt").await),
        FileError::AlreadyExists
    ));

    files::rename(&server, "a.txt", "archive/a.txt").await?;
    assert_eq!(std::fs::read_to_string(root.join("archive/a.txt"))?, "a");

    Ok(())
}

#[laravel::test]
async fn zip_entries_cannot_climb_out_of_the_destination(_app: Application) -> laravel::Result<()> {
    let (server, root, scratch) = server_with_files().await?;
    let mut zip = zip::ZipWriter::new(std::fs::File::create(root.join("evil.zip"))?);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("../../zip-slip.txt", options)?;
    zip.write_all(b"pwned")?;
    zip.finish()?;

    assert!(matches!(
        file_error(files::extract(&server, "evil.zip", "").await),
        FileError::UnsafeArchive
    ));
    assert!(!scratch.join("zip-slip.txt").exists());

    Ok(())
}

#[laravel::test]
async fn tar_entries_cannot_climb_out_or_plant_links(_app: Application) -> laravel::Result<()> {
    let (server, root, scratch) = server_with_files().await?;

    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        std::fs::File::create(root.join("links.tar.gz"))?,
        flate2::Compression::default(),
    ));
    let mut link = tar::Header::new_gnu();
    link.set_entry_type(tar::EntryType::Symlink);
    link.set_size(0);
    builder.append_link(&mut link, "etc", "/etc")?;
    let mut file = tar::Header::new_gnu();
    file.set_size(2);
    builder.append_data(&mut file, "kept.txt", &b"ok"[..])?;
    builder.into_inner()?.finish()?;

    files::extract(&server, "links.tar.gz", "out").await?;
    assert!(
        std::fs::symlink_metadata(root.join("out/etc")).is_err(),
        "links are skipped"
    );
    assert_eq!(std::fs::read_to_string(root.join("out/kept.txt"))?, "ok");

    let mut header = tar::Header::new_old();
    header.as_old_mut().name[..15].copy_from_slice(b"../tar-slip.txt");
    header.set_size(5);
    header.set_cksum();
    let mut evil = tar::Builder::new(flate2::write::GzEncoder::new(
        std::fs::File::create(root.join("evil.tar.gz"))?,
        flate2::Compression::default(),
    ));
    evil.append(&header, &b"pwned"[..])?;
    evil.into_inner()?.finish()?;

    assert!(matches!(
        file_error(files::extract(&server, "evil.tar.gz", "").await),
        FileError::UnsafeArchive
    ));
    assert!(!scratch.join("servers/tar-slip.txt").exists());
    assert!(!scratch.join("tar-slip.txt").exists());

    Ok(())
}

#[laravel::test]
async fn extraction_stops_at_the_disk_limit(_app: Application) -> laravel::Result<()> {
    let (mut server, root, _) = server_with_files().await?;
    let mut limits = server.limits;
    limits.disk_mb = 1;
    update!(server { limits: limits }).await?;

    let mut zip = zip::ZipWriter::new(std::fs::File::create(root.join("bomb.zip"))?);
    zip.start_file("zeros.bin", zip::write::SimpleFileOptions::default())?;
    zip.write_all(&vec![0_u8; 3 * 1024 * 1024])?;
    zip.finish()?;

    assert!(matches!(
        file_error(files::extract(&server, "bomb.zip", "out").await),
        FileError::DiskFull
    ));
    assert!(!root.join("out/zeros.bin").exists());

    Ok(())
}

#[laravel::test]
async fn folders_compress_and_extract_back(_app: Application) -> laravel::Result<()> {
    let (server, root, _) = server_with_files().await?;
    std::fs::create_dir_all(root.join("world/region"))?;
    std::fs::write(root.join("world/level.dat"), "level")?;
    std::fs::write(root.join("world/region/r.0.0.mca"), "chunks")?;

    let archive = files::compress(&server, "", &["world".to_owned()]).await?;
    assert!(archive.starts_with("archive-") && archive.ends_with(".tar.gz"));

    files::extract(&server, &archive, "restored").await?;
    assert_eq!(std::fs::read_to_string(root.join("restored/world/level.dat"))?, "level");
    assert_eq!(
        std::fs::read_to_string(root.join("restored/world/region/r.0.0.mca"))?,
        "chunks"
    );

    Ok(())
}

#[laravel::test]
async fn archives_of_a_subfolder_extract_back_in_place(_app: Application) -> laravel::Result<()> {
    let (server, root, _) = server_with_files().await?;
    std::fs::create_dir_all(root.join("plugins/Essentials"))?;
    std::fs::write(root.join("plugins/Essentials/config.yml"), "ok")?;

    let first = files::compress(&server, "plugins", &["Essentials".to_owned()]).await?;
    let second = files::compress(&server, "plugins", &["Essentials".to_owned()]).await?;
    assert!(first.starts_with("plugins/archive-"));
    assert_ne!(first, second, "a second archive never replaces the first");

    std::fs::remove_dir_all(root.join("plugins/Essentials"))?;
    files::extract(&server, &first, "plugins").await?;

    assert_eq!(
        std::fs::read_to_string(root.join("plugins/Essentials/config.yml"))?,
        "ok"
    );
    assert!(!root.join("plugins/plugins").exists());

    Ok(())
}
