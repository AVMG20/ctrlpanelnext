use laravel::console::{Console, command};
use laravel::db::{self, col};

use crate::config::demo::Demo;
use crate::models::{Server, Setting};
use crate::runtime::stats::Samples;
use crate::runtime::{self, Docker, backups, spec};
use crate::seeders;
use crate::settings;

/// Put the public demo back to its seeded state (demo mode only).
#[command("demo:reset")]
async fn reset_command(console: &mut Console) -> laravel::Result<()> {
    reset().await?;

    console.success("The demo is back to its seeded state.");

    Ok(())
}

/// Puts the demo back to its seeded state: every server's container and files go, then every
/// account, the catalog, and the settings (except Docker's), and the demo seed runs again.
/// Refuses outside demo mode, where it would wipe a real store.
pub async fn reset() -> laravel::Result<()> {
    if !Demo::is_on() {
        return Err(laravel::Error::msg(
            "demo:reset only runs in demo mode (APP_DEMO=true): it deletes every account, server, and product.",
        ));
    }

    let docker = laravel::resolve::<dyn Docker>().await?;
    let samples = laravel::resolve::<Samples>().await?;
    let docker_settings = Setting::get::<settings::Docker>().await?;

    for server in Server::all().await? {
        docker.remove_container(&spec::container_name(&server)).await?;
        remove_dir(runtime::data_dir(&docker_settings, &server)).await?;
        remove_dir(backups::directory(&docker_settings, &server)).await?;
        samples.forget(server.id);
    }

    for table in [
        "server_stats",
        "backups",
        "credit_transactions",
        "notifications",
        "allocations",
        "servers",
        "products",
        "categories",
        "addons",
        "game_templates",
        "users",
        "sessions",
    ] {
        db::table(table).delete().await?;
    }
    db::table("settings").filter(col("key").ne("docker")).delete().await?;

    seeders::database().await
}

async fn remove_dir(path: std::path::PathBuf) -> laravel::Result<()> {
    match tokio::fs::remove_dir_all(&path).await {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}
