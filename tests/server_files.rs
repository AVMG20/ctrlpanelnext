mod support;

use std::path::PathBuf;

use app::models::{Server, Setting, User};
use app::runtime;
use app::settings;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;

/// An installed server owned by a customer, with a small world in its data directory.
async fn server_with_files() -> laravel::Result<(Server, User, PathBuf, PathBuf)> {
    let scratch = support::scratch_storage().await?;
    let owner = User::factory().create().await?;
    let server = create!(Server::factory().active() { user: &owner, name: "Survival" }).await?;
    let settings = Setting::get::<settings::Docker>().await?;
    let root = runtime::data_dir(&settings, &server);

    std::fs::create_dir_all(root.join("world"))?;
    std::fs::write(root.join("world/level.dat"), "level")?;
    std::fs::write(root.join("server.properties"), "motd=Hello\n")?;

    Ok((server, owner, root, scratch))
}

fn url(server: &Server, path: &str) -> String {
    format!("/servers/{}/{path}", server.uuid)
}

#[laravel::test]
async fn owners_browse_their_servers_files(app: Application) -> laravel::Result<()> {
    let (server, owner, _, _) = server_with_files().await?;

    app.get(url(&server, "files"))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Server/Files")
        .equals("directory", "")
        .has_count("entries", 2)
        .equals("entries.0.name", "world")
        .equals("entries.0.kind", "directory")
        .equals("entries.1.name", "server.properties")
        .equals("entries.1.size", 11)
        .equals("disk.limit_bytes", 10_240_u64 * 1024 * 1024)
        .equals("problem", json!(null));

    app.get(url(&server, "files?directory=/world/"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("directory", "world")
        .equals("entries.0.path", "world/level.dat");

    Ok(())
}

#[laravel::test]
async fn missing_folders_and_escapes_are_explained_on_the_page(app: Application) -> laravel::Result<()> {
    let (server, owner, _, _) = server_with_files().await?;

    app.get(url(&server, "files?directory=plugins"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("entries", 0)
        .equals("problem", "That file or folder doesn't exist.");

    app.get(url(&server, "files?directory=../"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("entries", 0)
        .equals("problem", "That path is outside the server's files.");

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_reach_the_files(app: Application) -> laravel::Result<()> {
    let (server, _, root, _) = server_with_files().await?;
    let stranger = User::factory().create().await?;

    app.get(url(&server, "files"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get(url(&server, "files/edit?path=server.properties"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get(url(&server, "files/downloads?path=server.properties"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.put(url(&server, "files?path=server.properties"))
        .acting_as(&stranger)
        .header("content-type", "text/plain")
        .body("motd=Mine")
        .await
        .assert_not_found();
    app.delete(url(&server, "files"))
        .acting_as(&stranger)
        .json(json!({ "paths": ["world"] }))
        .await
        .assert_not_found();
    app.post(url(&server, "files"))
        .acting_as(&stranger)
        .json(json!({ "path": "x.txt" }))
        .await
        .assert_not_found();
    app.post(url(&server, "files/moves"))
        .acting_as(&stranger)
        .json(json!({ "from": "world", "to": "mine" }))
        .await
        .assert_not_found();
    app.post(url(&server, "files/directories"))
        .acting_as(&stranger)
        .json(json!({ "path": "mine" }))
        .await
        .assert_not_found();
    app.post(url(&server, "files/archives"))
        .acting_as(&stranger)
        .json(json!({ "names": ["world"] }))
        .await
        .assert_not_found();
    app.post(url(&server, "files/extractions"))
        .acting_as(&stranger)
        .json(json!({ "path": "world.zip" }))
        .await
        .assert_not_found();
    app.post(url(&server, "files/uploads"))
        .acting_as(&stranger)
        .header("accept", "application/json")
        .attach("files[]", Attachment::from_data(b"x".to_vec(), "x.txt"))
        .await
        .assert_not_found();

    assert_eq!(std::fs::read_to_string(root.join("server.properties"))?, "motd=Hello\n");
    assert!(root.join("world/level.dat").exists());
    assert!(!root.join("x.txt").exists());

    Ok(())
}

#[laravel::test]
async fn text_files_open_in_the_editor_and_save_byte_for_byte(app: Application) -> laravel::Result<()> {
    let (server, owner, root, _) = server_with_files().await?;

    app.get(url(&server, "files/edit?path=server.properties"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Server/FileEditor")
        .equals("path", "server.properties")
        .equals("document", json!({ "kind": "text", "text": "motd=Hello\n" }));

    app.put(url(&server, "files?path=server.properties"))
        .acting_as(&owner)
        .header("content-type", "text/plain")
        .body("  motd=Changed\n\n")
        .await
        .assert_no_content();

    assert_eq!(
        std::fs::read_to_string(root.join("server.properties"))?,
        "  motd=Changed\n\n"
    );

    Ok(())
}

#[laravel::test]
async fn binary_and_large_files_are_not_opened_in_the_editor(app: Application) -> laravel::Result<()> {
    let (server, owner, root, _) = server_with_files().await?;
    std::fs::write(root.join("level.dat"), [0x1f, 0x8b, 0x00, 0xff])?;
    std::fs::write(
        root.join("huge.log"),
        vec![b'a'; runtime::files::EDITOR_LIMIT as usize + 1],
    )?;

    app.get(url(&server, "files/edit?path=level.dat"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("document", json!({ "kind": "binary" }));

    app.get(url(&server, "files/edit?path=huge.log"))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("document", json!({ "kind": "too_large" }));

    Ok(())
}

#[laravel::test]
async fn paths_outside_the_servers_files_are_refused(app: Application) -> laravel::Result<()> {
    let (server, owner, _, scratch) = server_with_files().await?;
    std::fs::write(scratch.join("secret.txt"), "top secret")?;

    app.get(url(&server, "files/edit?path=../../secret.txt"))
        .acting_as(&owner)
        .await
        .assert_unprocessable();
    app.get(url(&server, "files/downloads?path=world/../../../secret.txt"))
        .acting_as(&owner)
        .await
        .assert_unprocessable();
    app.put(url(&server, "files?path=../../secret.txt"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .header("content-type", "text/plain")
        .body("overwritten")
        .await
        .assert_unprocessable();
    app.delete(url(&server, "files"))
        .acting_as(&owner)
        .json(json!({ "paths": ["../../secret.txt"] }))
        .await
        .assert_unprocessable();
    app.post(url(&server, "files/moves"))
        .acting_as(&owner)
        .json(json!({ "from": "server.properties", "to": "../../stolen.properties" }))
        .await
        .assert_unprocessable();
    app.post(url(&server, "files/uploads"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .form([("directory", "../..")])
        .attach("files[]", Attachment::from_data(b"x".to_vec(), "planted.txt"))
        .await
        .assert_unprocessable();

    assert_eq!(std::fs::read_to_string(scratch.join("secret.txt"))?, "top secret");
    assert!(!scratch.join("planted.txt").exists());
    assert!(!scratch.join("stolen.properties").exists());

    Ok(())
}

#[laravel::test]
async fn symlinks_cannot_reach_outside_the_servers_files(app: Application) -> laravel::Result<()> {
    let (server, owner, root, scratch) = server_with_files().await?;
    std::fs::write(scratch.join("secret.txt"), "top secret")?;
    std::os::unix::fs::symlink(scratch.join("secret.txt"), root.join("escape.txt"))?;

    let response = app
        .get(url(&server, "files/downloads?path=escape.txt"))
        .acting_as(&owner)
        .await;
    response.assert_client_error();
    assert!(!response.text().contains("top secret"));

    app.put(url(&server, "files?path=escape.txt"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .header("content-type", "text/plain")
        .body("overwritten")
        .await
        .assert_client_error();

    assert_eq!(std::fs::read_to_string(scratch.join("secret.txt"))?, "top secret");

    Ok(())
}

#[laravel::test]
async fn files_and_folders_are_created_renamed_and_deleted(app: Application) -> laravel::Result<()> {
    let (server, owner, root, _) = server_with_files().await?;

    app.post(url(&server, "files"))
        .acting_as(&owner)
        .json(json!({ "path": "plugins/config.yml" }))
        .await
        .assert_created();
    assert_eq!(std::fs::read_to_string(root.join("plugins/config.yml"))?, "");

    app.post(url(&server, "files"))
        .acting_as(&owner)
        .json(json!({ "path": "server.properties" }))
        .await
        .assert_status(409);
    assert_eq!(std::fs::read_to_string(root.join("server.properties"))?, "motd=Hello\n");

    app.post(url(&server, "files/directories"))
        .acting_as(&owner)
        .json(json!({ "path": "backups/old" }))
        .await
        .assert_created();
    assert!(root.join("backups/old").is_dir());

    app.post(url(&server, "files/directories"))
        .acting_as(&owner)
        .json(json!({ "path": "backups/old" }))
        .await
        .assert_unprocessable()
        .assert_json(json!({ "message": "A folder with that name already exists." }));

    app.post(url(&server, "files/moves"))
        .acting_as(&owner)
        .json(json!({ "from": "plugins/config.yml", "to": "plugins/settings.yml" }))
        .await
        .assert_no_content();
    assert!(root.join("plugins/settings.yml").is_file());
    assert!(!root.join("plugins/config.yml").exists());

    app.post(url(&server, "files/moves"))
        .acting_as(&owner)
        .json(json!({ "from": "plugins/settings.yml", "to": "server.properties" }))
        .await
        .assert_status(409);

    app.delete(url(&server, "files"))
        .acting_as(&owner)
        .json(json!({ "paths": ["plugins", "backups"] }))
        .await
        .assert_no_content();
    assert!(!root.join("plugins").exists());
    assert!(!root.join("backups").exists());
    assert!(root.join("world/level.dat").exists());

    Ok(())
}

#[laravel::test]
async fn uploads_land_in_the_folder_and_download_again(app: Application) -> laravel::Result<()> {
    let (server, owner, root, _) = server_with_files().await?;

    app.post(url(&server, "files/uploads"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .form([("directory", "plugins")])
        .attach(
            "files[]",
            Attachment::from_data(b"jar bytes".to_vec(), "Essentials.jar"),
        )
        .attach("files[]", Attachment::from_data(b"name: x\n".to_vec(), "plugin.yml"))
        .await
        .assert_created();

    assert_eq!(std::fs::read(root.join("plugins/Essentials.jar"))?, b"jar bytes");
    assert_eq!(std::fs::read(root.join("plugins/plugin.yml"))?, b"name: x\n");

    let download = app
        .get(url(&server, "files/downloads?path=plugins/Essentials.jar"))
        .acting_as(&owner)
        .await;
    download.assert_ok().assert_download("Essentials.jar");
    assert_eq!(download.text(), "jar bytes");

    Ok(())
}

#[laravel::test]
async fn uploads_stop_at_the_disk_limit(app: Application) -> laravel::Result<()> {
    let (mut server, owner, root, _) = server_with_files().await?;
    laravel::model::update!(server {
        limits: app::models::Limits {
            disk_mb: 1,
            ..server.limits
        }
    })
    .await?;

    app.post(url(&server, "files/uploads"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach("files[]", Attachment::fake("world.zip", 2_048))
        .await
        .assert_status(409);

    assert!(!root.join("world.zip").exists());
    assert!(
        std::fs::read_dir(&root)?
            .flatten()
            .all(|entry| !entry.file_name().to_string_lossy().starts_with(".upload-")),
        "the partial upload is removed"
    );

    Ok(())
}

#[laravel::test]
async fn folders_are_compressed_and_extracted(app: Application) -> laravel::Result<()> {
    let (server, owner, root, _) = server_with_files().await?;

    let archive = app
        .post(url(&server, "files/archives"))
        .acting_as(&owner)
        .json(json!({ "names": ["world", "server.properties"] }))
        .await
        .assert_created()
        .json()["path"]
        .as_str()
        .map(str::to_owned)
        .expect("the archive's path");
    assert!(archive.starts_with("archive-") && archive.ends_with(".tar.gz"));

    std::fs::create_dir_all(root.join("restore"))?;
    std::fs::rename(root.join(&archive), root.join("restore/world.tar.gz"))?;

    app.post(url(&server, "files/extractions"))
        .acting_as(&owner)
        .json(json!({ "path": "restore/world.tar.gz" }))
        .await
        .assert_no_content();

    assert_eq!(std::fs::read_to_string(root.join("restore/world/level.dat"))?, "level");
    assert_eq!(
        std::fs::read_to_string(root.join("restore/server.properties"))?,
        "motd=Hello\n"
    );

    app.post(url(&server, "files/extractions"))
        .acting_as(&owner)
        .json(json!({ "path": "server.properties" }))
        .await
        .assert_unprocessable();

    Ok(())
}
