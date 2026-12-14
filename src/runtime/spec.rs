//! Pure builders for what the runtime asks Docker to create. Every security property of a game
//! container is decided here, from data only, so it can be tested without Docker. The reasoning
//! behind each setting is in `docs/security.md`.

use std::collections::HashMap;
use std::path::Path;

use bollard::models::{
    ContainerCreateBody, HostConfig, HostConfigCgroupnsModeEnum, HostConfigLogConfig, Mount, MountBindOptions,
    MountBindOptionsPropagationEnum, MountType, NetworkCreateRequest, PortBinding, ResourcesUlimits, RestartPolicy,
    RestartPolicyNameEnum,
};

use crate::models::{Allocation, Capability, GameTemplate, PortProtocol, Server};
use crate::runtime::{RuntimeError, environment};
use crate::settings::Docker;

const MIB: i64 = 1024 * 1024;
const CPU_PERIOD: i64 = 100_000;

pub const MANAGED_LABEL: &str = "gg.ctrlpanel.managed";
pub const SERVER_LABEL: &str = "gg.ctrlpanel.server";
pub const OWNER_LABEL: &str = "gg.ctrlpanel.owner";

/// The deterministic container name for a server.
pub fn container_name(server: &Server) -> String {
    format!("ctrlpanel-{}", server.uuid)
}

/// The container a server runs in: its template's image, limits from its plan, its data directory
/// as the only mount, and its own allocations as the only published ports.
pub fn container(
    server: &Server,
    template: &GameTemplate,
    allocations: &[Allocation],
    settings: &Docker,
    data_dir: &Path,
) -> Result<ContainerCreateBody, RuntimeError> {
    let image = allowed_image(server, template)?;
    let mount = data_mount(template, data_dir)?;
    let env = container_environment(server, template)?;
    let cmd = match template.startup_command.as_deref().map(str::trim) {
        Some(command) if !command.is_empty() => {
            Some(environment::startup_arguments(command, &server.environment).map_err(RuntimeError::InvalidTemplate)?)
        }
        _ => None,
    };
    let ports = port_mappings(template, allocations)?;

    Ok(ContainerCreateBody {
        image: Some(image.to_owned()),
        cmd,
        env: Some(env),
        user: Some(if template.run_as_root {
            "0:0".to_owned()
        } else {
            format!("{}:{}", settings.runtime_uid, settings.runtime_gid)
        }),
        hostname: Some(server.uuid.simple().to_string()[..12].to_owned()),
        working_dir: Some(template.data_path.clone()),
        labels: Some(HashMap::from([
            (MANAGED_LABEL.to_owned(), "true".to_owned()),
            (SERVER_LABEL.to_owned(), server.uuid.to_string()),
            (OWNER_LABEL.to_owned(), server.user_id.to_string()),
        ])),
        exposed_ports: Some(ports.iter().map(|(container_port, _)| container_port.clone()).collect()),
        open_stdin: Some(true),
        stdin_once: Some(false),
        tty: Some(false),
        attach_stdin: Some(false),
        attach_stdout: Some(false),
        attach_stderr: Some(false),
        network_disabled: Some(false),
        stop_timeout: Some(settings.stop_timeout_seconds.into()),
        host_config: Some(host_config(server, template, settings, mount, ports)),
        ..Default::default()
    })
}

/// The bridge network every game container joins: containers reach the internet to download game
/// files, but never each other.
pub fn network(settings: &Docker) -> NetworkCreateRequest {
    NetworkCreateRequest {
        name: settings.network.clone(),
        driver: Some("bridge".into()),
        internal: Some(false),
        attachable: Some(false),
        enable_ipv6: Some(false),
        options: Some(HashMap::from([
            ("com.docker.network.bridge.enable_icc".to_owned(), "false".to_owned()),
            (
                "com.docker.network.bridge.enable_ip_masquerade".to_owned(),
                "true".to_owned(),
            ),
        ])),
        labels: Some(HashMap::from([(MANAGED_LABEL.to_owned(), "true".to_owned())])),
        ..Default::default()
    }
}

fn host_config(
    server: &Server,
    template: &GameTemplate,
    settings: &Docker,
    mount: Mount,
    ports: Vec<(String, PortBinding)>,
) -> HostConfig {
    let limits = &server.limits;
    let memory = i64::from(limits.memory_mb) * MIB;
    let mut port_bindings: HashMap<String, Option<Vec<PortBinding>>> = HashMap::new();
    for (container_port, binding) in ports {
        port_bindings
            .entry(container_port)
            .or_default()
            .get_or_insert_default()
            .push(binding);
    }

    HostConfig {
        privileged: Some(false),
        cap_drop: Some(vec!["ALL".into()]),
        cap_add: Some(
            template
                .capabilities
                .iter()
                .map(|capability| capability_name(*capability).into())
                .collect(),
        ),
        security_opt: Some(vec!["no-new-privileges:true".into()]),
        readonly_rootfs: Some(template.read_only_rootfs),
        tmpfs: Some(HashMap::from([(
            "/tmp".to_owned(),
            format!("rw,exec,nosuid,nodev,size={}m,mode=1777", settings.tmpfs_mb),
        )])),
        mounts: Some(vec![mount]),
        binds: Some(Vec::new()),
        volumes_from: Some(Vec::new()),
        devices: Some(Vec::new()),
        memory: Some(memory),
        memory_reservation: Some(memory),
        memory_swap: Some(memory + i64::from(limits.swap_mb) * MIB),
        oom_kill_disable: Some(false),
        cpu_period: (limits.cpu_percent > 0).then_some(CPU_PERIOD),
        cpu_quota: (limits.cpu_percent > 0).then(|| i64::from(limits.cpu_percent) * CPU_PERIOD / 100),
        pids_limit: Some(settings.pids_limit),
        ulimits: Some(vec![ResourcesUlimits {
            name: Some("nofile".into()),
            soft: Some(settings.nofile_limit),
            hard: Some(settings.nofile_limit),
        }]),
        log_config: Some(HostConfigLogConfig {
            typ: Some("json-file".into()),
            config: Some(HashMap::from([
                ("max-size".to_owned(), format!("{}m", settings.log_max_size_mb)),
                ("max-file".to_owned(), settings.log_max_files.to_string()),
            ])),
        }),
        network_mode: Some(settings.network.clone()),
        port_bindings: Some(port_bindings),
        publish_all_ports: Some(false),
        restart_policy: Some(RestartPolicy {
            name: Some(RestartPolicyNameEnum::NO),
            maximum_retry_count: None,
        }),
        ipc_mode: Some("private".into()),
        cgroupns_mode: Some(HostConfigCgroupnsModeEnum::PRIVATE),
        ..Default::default()
    }
}

/// Customers never pick an image: a server runs its template's image or one of its alternatives.
fn allowed_image<'a>(server: &'a Server, template: &GameTemplate) -> Result<&'a str, RuntimeError> {
    let allowed =
        server.image == template.docker_image || template.docker_images.iter().any(|image| image.image == server.image);

    if allowed {
        Ok(&server.image)
    } else {
        Err(RuntimeError::InvalidTemplate(format!(
            "The image `{}` isn't one of the template's images.",
            server.image
        )))
    }
}

fn data_mount(template: &GameTemplate, data_dir: &Path) -> Result<Mount, RuntimeError> {
    let target = Path::new(&template.data_path);
    let is_plain = |path: &Path| {
        path.components()
            .all(|part| matches!(part, std::path::Component::RootDir | std::path::Component::Normal(_)))
    };

    if !target.is_absolute() || target.parent().is_none() || !is_plain(target) {
        return Err(RuntimeError::InvalidTemplate(format!(
            "The data path `{}` must be an absolute directory other than `/`.",
            template.data_path
        )));
    }

    if !data_dir.is_absolute() || !is_plain(data_dir) {
        return Err(RuntimeError::InvalidTemplate(format!(
            "The server's data directory `{}` must be an absolute path.",
            data_dir.display()
        )));
    }

    Ok(Mount {
        typ: Some(MountType::BIND),
        source: Some(data_dir.to_string_lossy().into_owned()),
        target: Some(template.data_path.clone()),
        read_only: Some(false),
        bind_options: Some(MountBindOptions {
            propagation: Some(MountBindOptionsPropagationEnum::RPRIVATE),
            non_recursive: Some(true),
            create_mountpoint: Some(false),
            ..Default::default()
        }),
        ..Default::default()
    })
}

/// Only variables the template declares reach the container, and none may carry control
/// characters.
fn container_environment(server: &Server, template: &GameTemplate) -> Result<Vec<String>, RuntimeError> {
    let declared = |key: &str| {
        template.variables.iter().any(|variable| variable.key == key) || template.port_env.as_deref() == Some(key)
    };

    server
        .environment
        .iter()
        .map(|(key, value)| {
            if !environment::is_valid_key(key) || !declared(key) {
                return Err(RuntimeError::InvalidTemplate(format!(
                    "`{key}` isn't a variable of this game's template."
                )));
            }

            environment::check_value(value)
                .map_err(|problem| RuntimeError::InvalidTemplate(format!("{key}: {problem}")))?;

            Ok(format!("{key}={value}"))
        })
        .collect()
}

/// Publishes exactly the server's allocations on their IPs. The primary port maps to the port the
/// game listens on; extra ports map to themselves for plugins (voice chat, maps, query).
fn port_mappings(
    template: &GameTemplate,
    allocations: &[Allocation],
) -> Result<Vec<(String, PortBinding)>, RuntimeError> {
    if allocations.is_empty() {
        return Err(RuntimeError::InvalidTemplate(
            "The server has no ports allocated.".into(),
        ));
    }

    let primary = allocations
        .iter()
        .find(|allocation| allocation.is_primary)
        .unwrap_or(&allocations[0]);

    let mut mappings = Vec::new();

    for allocation in allocations {
        let is_primary = allocation.id == primary.id;
        let container_port = match (is_primary, template.port_env.is_some(), template.container_port) {
            (true, false, Some(port)) => port,
            _ => allocation.port,
        };
        let protocols: &[&str] = match (is_primary, template.protocol) {
            (true, PortProtocol::Tcp) => &["tcp"],
            (true, PortProtocol::Udp) => &["udp"],
            _ => &["tcp", "udp"],
        };

        for protocol in protocols {
            mappings.push((
                format!("{container_port}/{protocol}"),
                PortBinding {
                    host_ip: Some(allocation.ip.to_string()),
                    host_port: Some(allocation.port.to_string()),
                },
            ));
        }
    }

    Ok(mappings)
}

pub fn capability_name(capability: Capability) -> &'static str {
    match capability {
        Capability::Chown => "CHOWN",
        Capability::DacOverride => "DAC_OVERRIDE",
        Capability::Fowner => "FOWNER",
        Capability::Fsetid => "FSETID",
        Capability::Kill => "KILL",
        Capability::Setgid => "SETGID",
        Capability::Setuid => "SETUID",
        Capability::NetBindService => "NET_BIND_SERVICE",
        Capability::SysNice => "SYS_NICE",
    }
}
