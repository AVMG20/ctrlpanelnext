//! Game template files in the `ctrlpanel-template/1` format (`templates/README.md`, described by
//! `templates/schema/v1.json`): reading them with every problem named by its path, saving them as
//! [`GameTemplate`]s, and writing templates back out as files.

mod validation;

pub use validation::check;

use std::fmt;

use laravel::db::{self, Json};
use laravel::model::create;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::models::{
    Capability, DockerImage, GameTemplate, OptionKind, OrderOption, PortProtocol, ProductOption, TemplateVariable,
    VariableChoice,
};

pub const FORMAT: &str = "ctrlpanel-template/1";

/// The `templates/*.json` files as `(file name, contents)`, embedded at build time so seeding works
/// from a release binary.
pub const BUNDLED: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/templates.rs"));

/// One template file. Fields mirror `templates/schema/v1.json`, in the order the bundled files use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateFile {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub format: String,
    pub slug: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    pub image: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub startup: Option<String>,
    #[serde(default)]
    pub stop: Stop,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready_pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub console: Option<Console>,
    pub port: Port,
    pub data_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<Container>,
    pub variables: Vec<Variable>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageChoice {
    pub label: String,
    pub image: String,
}

/// How the game stops gracefully: `{ "command": "stop" }` or `{ "signal": "SIGTERM" }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stop {
    Command(String),
    Signal(Signal),
}

impl Default for Stop {
    fn default() -> Self {
        Self::Signal(Signal::Sigterm)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Signal {
    #[serde(rename = "SIGTERM")]
    Sigterm,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Console {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exec: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
    pub container: u16,
    pub protocol: PortProtocol,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
}

/// Exceptions to the runtime's hardened defaults.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Container {
    #[serde(default, skip_serializing_if = "is_false")]
    pub run_as_root: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<Capability>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub read_only_rootfs: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub default: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<Choice>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub editable: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub secret: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_option: Option<OrderOptionFile>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderOptionFile {
    pub required: bool,
    #[serde(default)]
    pub display: OptionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// Something wrong with a template file. `path` names the field in dot notation
/// (`variables.2.default`), and is empty for the file as a whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub path: String,
    pub message: String,
}

impl Problem {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            formatter.write_str(&self.message)
        } else {
            write!(formatter, "{}: {}", self.path, self.message)
        }
    }
}

/// A bundled template file that fails its checks, which the seeder refuses.
#[derive(Debug, thiserror::Error)]
#[error("templates/{file} has problems:\n{}", .problems.iter().map(|problem| format!("  - {problem}")).collect::<Vec<_>>().join("\n"))]
pub struct InvalidTemplate {
    pub file: String,
    pub problems: Vec<Problem>,
}

/// Reads a template from its JSON text, returning every problem found.
pub fn parse(source: &str) -> Result<TemplateFile, Vec<Problem>> {
    let file = deserialize(source)?;
    let problems = validation::check(&file);

    if problems.is_empty() { Ok(file) } else { Err(problems) }
}

/// Reads a template file from disk, which must also be named after its slug.
pub fn parse_file(file_name: &str, source: &str) -> Result<TemplateFile, Vec<Problem>> {
    let file = deserialize(source)?;
    let mut problems = validation::check(&file);

    if file_name != format!("{}.json", file.slug) {
        problems.push(Problem::new(
            "slug",
            format!(
                "The file is named `{file_name}`, so its slug must match it (`{}.json`).",
                file.slug
            ),
        ));
    }

    if problems.is_empty() { Ok(file) } else { Err(problems) }
}

/// Every bundled template, failing on the first file with problems.
pub fn bundled() -> Result<Vec<TemplateFile>, InvalidTemplate> {
    BUNDLED
        .iter()
        .map(|(name, source)| {
            parse_file(name, source).map_err(|problems| InvalidTemplate {
                file: (*name).to_owned(),
                problems,
            })
        })
        .collect()
}

/// Creates the template, or updates the one with the same slug, and brings the options of the
/// products built on it in line with its order options. Servers keep the settings they were bought
/// with, so updating a template only affects new servers.
pub async fn save(file: &TemplateFile) -> laravel::Result<GameTemplate> {
    db::transaction(async |_| {
        let template = store(file).await?;

        for product in template.products().get().await? {
            ProductOption::sync(&product, &template, &[]).await?;
        }

        Ok(template)
    })
    .await
}

async fn store(file: &TemplateFile) -> laravel::Result<GameTemplate> {
    let container = file.container.clone().unwrap_or_default();

    GameTemplate::update_or_create(
        GameTemplate::slug.eq(&file.slug),
        create!(GameTemplate {
            name: &file.name,
            description: file.description.as_deref(),
            docker_image: &file.image,
            docker_images: Json(file.images.iter().map(DockerImage::from).collect::<Vec<_>>()),
            startup_command: file.startup.as_deref(),
            stop_command: file.stop.command(),
            ready_pattern: file.ready_pattern.as_deref(),
            variables: Json(file.variables.iter().map(TemplateVariable::from).collect::<Vec<_>>()),
            port_env: file.port.env.as_deref(),
            container_port: file.port.container,
            protocol: file.port.protocol,
            data_path: &file.data_path,
            run_as_root: container.run_as_root,
            capabilities: Json(container.capabilities),
            read_only_rootfs: container.read_only_rootfs,
            console_exec: file.console.as_ref().and_then(|console| console.exec.as_deref()),
            source: file.source.as_deref(),
            notes: file.notes.as_deref(),
            ..
        }),
    )
    .await
}

impl TemplateFile {
    /// The file as JSON, indented like the bundled templates.
    pub fn to_json(&self) -> String {
        let mut output = Vec::new();
        let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
        let mut serializer = serde_json::Serializer::with_formatter(&mut output, formatter);
        self.serialize(&mut serializer)
            .expect("template files always serialize");
        output.push(b'\n');

        String::from_utf8(output).expect("serde_json writes UTF-8")
    }

    /// The variables the order page asks about.
    pub fn order_options(&self) -> impl Iterator<Item = &Variable> {
        self.variables.iter().filter(|variable| variable.order_option.is_some())
    }
}

impl From<&GameTemplate> for TemplateFile {
    fn from(template: &GameTemplate) -> Self {
        let container = Container {
            run_as_root: template.run_as_root,
            capabilities: template.capabilities.to_vec(),
            read_only_rootfs: template.read_only_rootfs,
        };

        Self {
            schema: Some("./schema/v1.json".into()),
            format: FORMAT.into(),
            slug: template.slug.clone(),
            name: template.name.clone(),
            description: template.description.clone(),
            notes: template.notes.clone(),
            source: template.source.clone(),
            image: template.docker_image.clone(),
            images: template
                .docker_images
                .iter()
                .map(|image| ImageChoice {
                    label: image.label.clone(),
                    image: image.image.clone(),
                })
                .collect(),
            startup: template.startup_command.clone(),
            stop: if template.stop_command.trim().is_empty() {
                Stop::default()
            } else {
                Stop::Command(template.stop_command.clone())
            },
            ready_pattern: template.ready_pattern.clone(),
            console: template.console_exec.clone().map(|exec| Console { exec: Some(exec) }),
            port: Port {
                container: template.container_port.unwrap_or_default(),
                protocol: template.protocol,
                env: template.port_env.clone(),
            },
            data_path: template.data_path.clone(),
            container: (container != Container::default()).then_some(container),
            variables: template.variables.iter().map(Variable::from).collect(),
        }
    }
}

impl Stop {
    /// The stop command as the model stores it: empty means `SIGTERM`.
    fn command(&self) -> &str {
        match self {
            Self::Command(command) => command,
            Self::Signal(Signal::Sigterm) => "",
        }
    }
}

impl From<&ImageChoice> for DockerImage {
    fn from(choice: &ImageChoice) -> Self {
        Self {
            label: choice.label.clone(),
            image: choice.image.clone(),
        }
    }
}

impl From<&Variable> for TemplateVariable {
    fn from(variable: &Variable) -> Self {
        Self {
            key: variable.key.clone(),
            label: variable.label.clone(),
            description: variable.description.clone(),
            default: variable.default.clone(),
            user_editable: variable.editable,
            rules: variable.stored_rules(),
            choices: variable
                .choices
                .iter()
                .flatten()
                .map(|choice| VariableChoice {
                    value: choice.value.clone(),
                    label: choice.label.clone(),
                })
                .collect(),
            secret: variable.secret,
            order_option: variable.order_option.as_ref().map(|option| OrderOption {
                required: option.required,
                display: option.display,
                label: option.label.clone(),
                hint: option.hint.clone(),
            }),
        }
    }
}

impl From<&TemplateVariable> for Variable {
    fn from(variable: &TemplateVariable) -> Self {
        let choices = (!variable.choices.is_empty()).then(|| {
            variable
                .choices
                .iter()
                .map(|choice| Choice {
                    value: choice.value.clone(),
                    label: choice.label.clone(),
                })
                .collect::<Vec<_>>()
        });

        Self {
            key: variable.key.clone(),
            label: variable.label.clone(),
            description: variable.description.clone(),
            default: variable.default.clone(),
            rules: file_rules(variable.rules.as_deref(), choices.as_deref()),
            choices,
            editable: variable.user_editable,
            secret: variable.secret,
            order_option: variable.order_option.as_ref().map(|option| OrderOptionFile {
                required: option.required,
                display: option.display,
                label: option.label.clone(),
                hint: option.hint.clone(),
            }),
        }
    }
}

impl Variable {
    /// The file's rules plus what its choices imply, so rule-based validation of customer input
    /// accepts exactly the choices.
    fn stored_rules(&self) -> Option<String> {
        let Some(choices) = &self.choices else {
            return self.rules.clone();
        };

        let mut rules: Vec<String> = self.rules.iter().cloned().collect();
        if implies_required(choices) && !has_rule(self.rules.as_deref(), "required") {
            rules.push("required".into());
        }
        rules.push(in_rule(choices));

        Some(rules.join("|"))
    }
}

/// Undoes [`Variable::stored_rules`], leaving out what the choices imply.
fn file_rules(stored: Option<&str>, choices: Option<&[Choice]>) -> Option<String> {
    let stored = stored?;
    let Some(choices) = choices else {
        return Some(stored.to_owned());
    };

    let mut rules = strip_rule(stored, &in_rule(choices));
    if implies_required(choices) {
        rules = strip_rule(rules, "required");
    }

    (!rules.is_empty()).then(|| rules.to_owned())
}

fn strip_rule<'a>(rules: &'a str, rule: &str) -> &'a str {
    if rules == rule {
        return "";
    }

    rules
        .strip_suffix(rule)
        .and_then(|rest| rest.strip_suffix('|'))
        .unwrap_or(rules)
}

fn implies_required(choices: &[Choice]) -> bool {
    choices.iter().all(|choice| !choice.value.is_empty())
}

fn has_rule(rules: Option<&str>, name: &str) -> bool {
    rules.is_some_and(|rules| rules.split('|').any(|rule| rule.trim() == name))
}

fn in_rule(choices: &[Choice]) -> String {
    let values: Vec<&str> = choices.iter().map(|choice| choice.value.as_str()).collect();

    format!("in:{}", values.join(","))
}

/// Reads the JSON into a [`TemplateFile`], reporting each variable's structural problems
/// separately so one bad variable doesn't hide the others.
fn deserialize(source: &str) -> Result<TemplateFile, Vec<Problem>> {
    let value: Value = serde_json::from_str(source)
        .map_err(|error| vec![Problem::new("", format!("This isn't valid JSON: {error}."))])?;
    let Value::Object(mut object) = value else {
        return Err(vec![Problem::new("", "A template is a JSON object.")]);
    };

    check_format(&object)?;

    let mut problems = Vec::new();
    let mut variables = Vec::new();
    if let Some(Value::Array(values)) = object.get_mut("variables") {
        for (index, value) in std::mem::take(values).into_iter().enumerate() {
            match from_value::<Variable>(value, &format!("variables.{index}")) {
                Ok(variable) => variables.push(variable),
                Err(problem) => problems.push(problem),
            }
        }
    }

    match from_value::<TemplateFile>(Value::Object(object), "") {
        Ok(mut file) if problems.is_empty() => {
            file.variables = variables;
            Ok(file)
        }
        Ok(_) => Err(problems),
        Err(problem) => {
            problems.insert(0, problem);
            Err(problems)
        }
    }
}

/// Refuses other formats before anything else, since their fields may mean something else.
fn check_format(object: &Map<String, Value>) -> Result<(), Vec<Problem>> {
    match object.get("format") {
        Some(Value::String(format)) if format == FORMAT => Ok(()),
        Some(Value::String(format)) => Err(vec![Problem::new(
            "format",
            format!("`{format}` isn't a format this version reads; it reads `{FORMAT}`."),
        )]),
        _ => Err(vec![Problem::new("format", format!("The format must be `{FORMAT}`."))]),
    }
}

fn from_value<T: serde::de::DeserializeOwned>(value: Value, prefix: &str) -> Result<T, Problem> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let mut path: Vec<String> = Vec::new();
        if !prefix.is_empty() {
            path.push(prefix.to_owned());
        }
        for segment in error.path() {
            path.push(match segment {
                serde_path_to_error::Segment::Seq { index } => index.to_string(),
                serde_path_to_error::Segment::Map { key } | serde_path_to_error::Segment::Enum { variant: key } => {
                    key.clone()
                }
                serde_path_to_error::Segment::Unknown => "?".into(),
            });
        }

        let message = error.into_inner().to_string();
        if let Some(field) = message
            .strip_prefix("missing field `")
            .and_then(|rest| rest.strip_suffix('`'))
        {
            path.push(field.to_owned());
            return Problem::new(path.join("."), "This field is required.");
        }

        Problem::new(path.join("."), capitalize(&message))
    })
}

fn capitalize(message: &str) -> String {
    let mut chars = message.chars();

    match chars.next() {
        Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str().trim_end_matches('.')),
        None => String::new(),
    }
}

fn is_false(value: &bool) -> bool {
    !value
}
