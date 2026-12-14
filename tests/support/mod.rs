//! Shared fixtures for runtime tests: an in-memory Docker and a scratch data directory.
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::models::{Allocation, GameTemplate, Server, Setting};
use app::runtime::{ContainerInfo, ContainerUsage, Docker, RuntimeError};
use app::settings;
use async_trait::async_trait;
use bollard::models::{ContainerCreateBody, NetworkCreateRequest};
use futures::StreamExt;
use futures::stream::BoxStream;
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

#[derive(Clone, Debug)]
pub struct FakeContainer {
    pub config: ContainerCreateBody,
    pub running: bool,
    pub started_at: Option<String>,
}

/// Docker in memory. Writing the template's stop command to stdin stops the container, the way a
/// game shuts down when told to.
#[derive(Default)]
pub struct FakeDocker {
    pub offline: AtomicBool,
    pub containers: Mutex<HashMap<String, FakeContainer>>,
    pub networks: Mutex<Vec<NetworkCreateRequest>>,
    pub pulled: Mutex<Vec<String>>,
    pub stdin: Mutex<Vec<(String, String)>>,
    pub execs: Mutex<Vec<(String, Vec<String>)>>,
    pub stops: Mutex<Vec<String>>,
    pub kills: Mutex<Vec<String>>,
    pub logs: Mutex<Vec<String>>,
    pub stop_on: Mutex<Option<String>>,
}

impl FakeDocker {
    /// Swaps a fresh fake into the application's container.
    pub fn install(app: &Application) -> Arc<Self> {
        let docker = Arc::new(Self::default());
        app.swap_as(Arc::clone(&docker) as Arc<dyn Docker>);
        docker
    }

    pub fn go_offline(&self) {
        self.offline.store(true, Ordering::SeqCst);
    }

    pub fn container(&self, name: &str) -> Option<FakeContainer> {
        self.containers.lock().unwrap().get(name).cloned()
    }

    pub fn put_running(&self, name: &str) {
        self.containers.lock().unwrap().insert(
            name.to_owned(),
            FakeContainer {
                config: ContainerCreateBody::default(),
                running: true,
                started_at: Some("2026-12-09T10:00:00Z".into()),
            },
        );
    }

    fn check(&self) -> laravel::Result<()> {
        if self.offline.load(Ordering::SeqCst) {
            return Err(RuntimeError::NodeOffline.into());
        }

        Ok(())
    }

    fn set_running(&self, name: &str, running: bool) {
        if let Some(container) = self.containers.lock().unwrap().get_mut(name) {
            container.running = running;
            if running {
                container.started_at = Some("2026-12-09T10:00:00Z".into());
            }
        }
    }
}

#[async_trait]
impl Docker for FakeDocker {
    async fn ping(&self) -> laravel::Result<()> {
        self.check()
    }

    async fn ensure_network(&self, network: NetworkCreateRequest) -> laravel::Result<()> {
        self.check()?;
        self.networks.lock().unwrap().push(network);
        Ok(())
    }

    async fn pull_image(&self, image: &str, progress: &(dyn Fn(String) + Send + Sync)) -> laravel::Result<()> {
        self.check()?;
        progress(format!("{image}: Pull complete"));
        self.pulled.lock().unwrap().push(image.to_owned());
        Ok(())
    }

    async fn create_container(&self, name: &str, config: ContainerCreateBody) -> laravel::Result<String> {
        self.check()?;
        self.containers.lock().unwrap().insert(
            name.to_owned(),
            FakeContainer {
                config,
                running: false,
                started_at: None,
            },
        );
        Ok(format!("id-{name}"))
    }

    async fn remove_container(&self, name: &str) -> laravel::Result<()> {
        self.check()?;
        self.containers.lock().unwrap().remove(name);
        Ok(())
    }

    async fn start_container(&self, name: &str) -> laravel::Result<()> {
        self.check()?;
        self.set_running(name, true);
        Ok(())
    }

    async fn stop_container(&self, name: &str, _timeout: Duration) -> laravel::Result<()> {
        self.check()?;
        self.stops.lock().unwrap().push(name.to_owned());
        self.set_running(name, false);
        Ok(())
    }

    async fn kill_container(&self, name: &str) -> laravel::Result<()> {
        self.check()?;
        self.kills.lock().unwrap().push(name.to_owned());
        self.set_running(name, false);
        Ok(())
    }

    async fn inspect_container(&self, name: &str) -> laravel::Result<Option<ContainerInfo>> {
        self.check()?;
        Ok(self.container(name).map(|container| ContainerInfo {
            running: container.running,
            started_at: container.started_at,
            ..ContainerInfo::default()
        }))
    }

    async fn container_stats(&self, name: &str) -> laravel::Result<Option<ContainerUsage>> {
        self.check()?;
        Ok(self
            .container(name)
            .filter(|container| container.running)
            .map(|_| ContainerUsage {
                cpu_percent: 42.0,
                memory_bytes: 512 * 1024 * 1024,
                ..ContainerUsage::default()
            }))
    }

    async fn write_stdin(&self, name: &str, line: &str) -> laravel::Result<()> {
        self.check()?;
        self.stdin.lock().unwrap().push((name.to_owned(), line.to_owned()));
        if self.stop_on.lock().unwrap().as_deref() == Some(line) {
            self.set_running(name, false);
        }
        Ok(())
    }

    async fn exec(&self, name: &str, command: Vec<String>) -> laravel::Result<()> {
        self.check()?;
        self.execs.lock().unwrap().push((name.to_owned(), command));
        Ok(())
    }

    async fn logs(&self, _name: &str, tail: usize, _since: Option<i64>) -> laravel::Result<Vec<String>> {
        self.check()?;
        let logs = self.logs.lock().unwrap();
        Ok(logs.iter().rev().take(tail).rev().cloned().collect())
    }

    async fn follow_logs(
        &self,
        _name: &str,
        _since: Option<i64>,
    ) -> laravel::Result<BoxStream<'static, laravel::Result<String>>> {
        self.check()?;
        Ok(futures::stream::empty().boxed())
    }
}

/// Points the runtime's data and backup directories at a fresh scratch directory. Scratch
/// directories from earlier runs are removed once they're an hour old.
pub async fn scratch_storage() -> laravel::Result<PathBuf> {
    remove_stale_scratch();

    let root = std::env::temp_dir().join(format!("ctrlpanel-tests-{}", laravel::str::uuid()));
    std::fs::create_dir_all(&root)?;

    let docker = settings::Docker {
        data_path: root.join("servers").to_string_lossy().into_owned(),
        backups_path: root.join("backups").to_string_lossy().into_owned(),
        runtime_uid: uid(),
        runtime_gid: gid(),
        ..settings::Docker::default()
    };
    Setting::put(&docker).await?;

    Ok(root)
}

fn remove_stale_scratch() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };

    for entry in entries.flatten() {
        let stale = entry.file_name().to_string_lossy().starts_with("ctrlpanel-tests-")
            && entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .is_ok_and(|modified| modified.elapsed().unwrap_or_default() > Duration::from_secs(3600));

        if stale {
            std::fs::remove_dir_all(entry.path()).ok();
        }
    }
}

/// A server on a Minecraft-like template, with one primary port, ready to install.
pub async fn installable_server() -> laravel::Result<Server> {
    let template = create!(GameTemplate::factory() {
        docker_image: "itzg/minecraft-server:latest",
        stop_command: "stop",
        port_env: "SERVER_PORT",
        container_port: 25565_u16,
        data_path: "/data",
        variables: Json(vec![app::models::TemplateVariable {
            key: "EULA".into(),
            label: "EULA".into(),
            default: "TRUE".into(),
            ..Default::default()
        }]),
    })
    .await?;

    let server = create!(Server::factory() {
        game_template: &template,
        image: "itzg/minecraft-server:latest",
        environment: Json(std::collections::BTreeMap::from([
            ("EULA".to_owned(), "TRUE".to_owned()),
            ("SERVER_PORT".to_owned(), "25600".to_owned()),
        ])),
    })
    .await?;

    Allocation::factory().count(3).create().await?;

    Ok(server)
}

/// The user running the tests, so preparing data directories never needs root.
pub fn uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(env!("CARGO_MANIFEST_DIR")).map_or(1000, |metadata| metadata.uid())
}

pub fn gid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(env!("CARGO_MANIFEST_DIR")).map_or(1000, |metadata| metadata.gid())
}
