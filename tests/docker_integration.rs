//! Runs against the local Docker Engine: `cargo test --test docker_integration -- --ignored`.

mod support;

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::panic::AssertUnwindSafe;

use app::models::{Allocation, GameTemplate, Server, Setting};
use app::runtime::{self, DestroyServer, Docker, InstallServer, PowerAction, PowerServer, PowerState, spec};
use app::settings;
use bollard::exec::{StartExecOptions, StartExecResults};
use bollard::models::ExecConfig;
use futures::{FutureExt, StreamExt};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

const IMAGE: &str = "busybox:1.37";

#[laravel::test]
#[ignore = "needs a local Docker Engine"]
async fn real_containers_get_every_security_setting(app: Application) -> laravel::Result<()> {
    support::scratch_storage().await?;
    let mut docker_settings = Setting::get::<settings::Docker>().await?;
    docker_settings.network = format!("ctrlpanel-test-{}", &laravel::str::uuid().simple().to_string()[..8]);
    docker_settings.stop_timeout_seconds = 3;
    Setting::put(&docker_settings).await?;

    let template = create!(GameTemplate::factory() {
        docker_image: IMAGE,
        startup_command: r#"sh -c 'echo Server ready; while read line; do echo "got $line"; [ "$line" = stop ] && exit 0; done'"#,
        stop_command: "stop",
        ready_pattern: "Server ready",
        container_port: 7777_u16,
        data_path: "/data",
        read_only_rootfs: true,
    })
    .await?;
    let server = create!(Server::factory() {
        game_template: &template,
        image: IMAGE,
        environment: Json(BTreeMap::new()),
    })
    .await?;
    let port = 38_000 + (laravel::str::uuid().as_u128() % 2000) as u16;
    create!(Allocation {
        ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        port
    })
    .await?;

    let outcome = AssertUnwindSafe(check(&app, &server, port, &docker_settings))
        .catch_unwind()
        .await;

    app.job(DestroyServer { server: server.clone() })
        .await
        .assert_succeeded();
    let client = bollard::Docker::connect_with_defaults().expect("a Docker client");
    client.remove_network(&docker_settings.network).await.ok();

    outcome.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

async fn check(app: &Application, server: &Server, port: u16, settings: &settings::Docker) -> laravel::Result<()> {
    let client = bollard::Docker::connect_with_defaults().expect("a Docker client");
    let name = spec::container_name(server);

    app.job(InstallServer {
        server: server.clone(),
        wipe: false,
    })
    .await
    .assert_succeeded();
    let server = Server::find_or_fail(server.id).await?;
    assert_eq!(server.install_error, None, "the install should succeed");

    let container = client
        .inspect_container(&name, None)
        .await
        .expect("the container exists");
    let config = container.config.expect("a config");
    let host = container.host_config.expect("a host config");

    assert_eq!(
        config.user,
        Some(format!("{}:{}", settings.runtime_uid, settings.runtime_gid))
    );
    assert_eq!(host.privileged, Some(false));
    assert_eq!(host.cap_drop, Some(vec!["ALL".to_owned()]));
    assert!(host.cap_add.unwrap_or_default().is_empty());
    assert_eq!(host.security_opt, Some(vec!["no-new-privileges:true".to_owned()]));
    assert_eq!(host.readonly_rootfs, Some(true));
    assert_eq!(host.memory, Some(2048 * 1024 * 1024));
    assert_eq!(host.memory_swap, Some(2048 * 1024 * 1024));
    assert_eq!(host.cpu_quota, Some(100_000));
    assert_eq!(host.pids_limit, Some(512));
    assert_eq!(host.network_mode.as_deref(), Some(settings.network.as_str()));
    assert_eq!(host.log_config.and_then(|log| log.typ).as_deref(), Some("json-file"));

    let mounts = container.mounts.unwrap_or_default();
    assert_eq!(mounts.len(), 1, "only the data directory is mounted: {mounts:?}");
    assert_eq!(mounts[0].destination.as_deref(), Some("/data"));

    let bindings = host.port_bindings.unwrap_or_default();
    assert_eq!(bindings.len(), 1);
    let binding = &bindings["7777/tcp"].as_ref().expect("a binding")[0];
    assert_eq!(binding.host_ip.as_deref(), Some("127.0.0.1"));
    assert_eq!(binding.host_port, Some(port.to_string()));

    let network = client
        .inspect_network(&settings.network, None)
        .await
        .expect("the network exists");
    assert_eq!(
        network
            .options
            .unwrap_or_default()
            .get("com.docker.network.bridge.enable_icc")
            .map(String::as_str),
        Some("false")
    );

    let process = exec(
        &client,
        &name,
        "grep -E '^(CapEff|NoNewPrivs)' /proc/self/status; id -u",
    )
    .await;
    assert!(process.contains("CapEff:\t0000000000000000"), "{process}");
    assert!(process.contains("NoNewPrivs:\t1"), "{process}");
    assert!(process.contains(&settings.runtime_uid.to_string()), "{process}");

    let writes = exec(
        &client,
        &name,
        "touch /etc/planted 2>/dev/null && echo root-writable; touch /tmp/ok && echo tmp-writable; touch /data/ok && echo data-writable",
    )
    .await;
    assert!(!writes.contains("root-writable"), "{writes}");
    assert!(writes.contains("tmp-writable"), "{writes}");
    assert!(writes.contains("data-writable"), "{writes}");

    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let state = runtime::status(&server).await?;
    assert_eq!(state.state, PowerState::Running);
    assert_eq!(state.memory_limit_bytes, 2048 * 1024 * 1024);

    let engine = laravel::resolve::<dyn Docker>().await?;
    let mut followed = engine.follow_logs(&name, None).await?;
    runtime::send_command(&server, "say $(id) `reboot`").await?;
    let echoed = tokio::time::timeout(std::time::Duration::from_secs(10), followed.next())
        .await
        .expect("the console echoes the command")
        .expect("a line")?;
    assert_eq!(echoed, "got say $(id) `reboot`");

    app.job(PowerServer {
        server: server.clone(),
        action: PowerAction::Stop,
    })
    .await
    .assert_succeeded();
    let stopped = runtime::status(&server).await?;
    assert_eq!(stopped.state, PowerState::Stopped);
    assert_eq!(stopped.exit_code, Some(0), "the stop command stopped it gracefully");

    Ok(())
}

async fn exec(client: &bollard::Docker, container: &str, script: &str) -> String {
    let exec = client
        .create_exec(
            container,
            ExecConfig {
                cmd: Some(vec!["sh".into(), "-c".into(), script.into()]),
                attach_stdout: Some(true),
                attach_stderr: Some(true),
                ..Default::default()
            },
        )
        .await
        .expect("an exec");

    let mut text = String::new();
    if let StartExecResults::Attached { mut output, .. } = client
        .start_exec(&exec.id, None::<StartExecOptions>)
        .await
        .expect("the exec starts")
    {
        while let Some(Ok(chunk)) = output.next().await {
            text.push_str(&chunk.to_string());
        }
    }

    text
}
