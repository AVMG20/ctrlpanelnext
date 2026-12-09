use std::collections::BTreeMap;

use laravel::db::Json;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Limits, Product};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PortProtocol {
    #[default]
    Tcp,
    Udp,
    TcpUdp,
}

/// An alternative image customers may switch to, such as another Java version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockerImage {
    pub label: String,
    pub image: String,
}

/// One environment variable the game's image reads.
///
/// `default` may contain the placeholders `{{memory_mb}}`, `{{heap_mb}}` (85% of memory, for JVM
/// games), `{{disk_mb}}`, `{{cpu_percent}}`, `{{port}}`, and `{{server_name}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateVariable {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub user_editable: bool,
    /// Validation rules for customer input, such as `required|in:easy,normal,hard`.
    #[serde(default)]
    pub rules: Option<String>,
}

/// The values a template's placeholders resolve to for one server.
pub struct EnvironmentContext<'a> {
    pub limits: &'a Limits,
    pub port: u16,
    pub server_name: &'a str,
}

/// A data-driven game definition, like a Pterodactyl egg.
#[model]
pub struct GameTemplate {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub docker_image: String,
    #[default]
    pub docker_images: Json<Vec<DockerImage>>,
    /// Overrides the image's own entrypoint command when set.
    pub startup_command: Option<String>,
    /// Written to the container's stdin to stop the game gracefully.
    #[default]
    pub stop_command: String,
    /// A regular expression that marks the server as started when a log line matches it.
    pub ready_pattern: Option<String>,
    #[default]
    pub variables: Json<Vec<TemplateVariable>>,
    /// The variable that receives the server's primary port, for images that listen where told.
    pub port_env: Option<String>,
    /// The port the game listens on inside the container when it can't be told another.
    pub container_port: Option<u16>,
    #[default]
    pub protocol: PortProtocol,
    /// Where the server's persistent files are mounted inside the container.
    #[default]
    pub data_path: String,
    pub notes: Option<String>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub products: HasMany<Product>,
}

impl GameTemplate {
    /// Resolves the container's environment: each variable's default, overridden by the values a
    /// customer chose (product options or editable variables), with placeholders filled in.
    pub fn environment(
        &self,
        chosen: &BTreeMap<String, String>,
        context: &EnvironmentContext<'_>,
    ) -> BTreeMap<String, String> {
        let mut environment: BTreeMap<String, String> = self
            .variables
            .iter()
            .map(|variable| (variable.key.clone(), variable.default.clone()))
            .collect();

        environment.extend(chosen.iter().map(|(key, value)| (key.clone(), value.clone())));

        if let Some(port_env) = &self.port_env {
            environment.insert(port_env.clone(), context.port.to_string());
        }

        environment
            .into_iter()
            .map(|(key, value)| (key, fill_placeholders(&value, context)))
            .collect()
    }
}

fn fill_placeholders(value: &str, context: &EnvironmentContext<'_>) -> String {
    let limits = context.limits;

    value
        .replace("{{memory_mb}}", &limits.memory_mb.to_string())
        .replace("{{heap_mb}}", &(u64::from(limits.memory_mb) * 85 / 100).to_string())
        .replace("{{disk_mb}}", &limits.disk_mb.to_string())
        .replace("{{cpu_percent}}", &limits.cpu_percent.to_string())
        .replace("{{port}}", &context.port.to_string())
        .replace("{{server_name}}", context.server_name)
}

#[factory(GameTemplate)]
pub struct GameTemplateFactory;

impl GameTemplateFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<GameTemplate> {
        create!(GameTemplate {
            name: fake.words(2),
            slug: fake.unique().slug(),
            docker_image: "itzg/minecraft-server:latest",
        })
    }
}
