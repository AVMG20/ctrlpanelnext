//! What `templates/schema/v1.json` asks beyond types, plus the checks a schema can't express.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::{Problem, TemplateFile, Variable};
use crate::models::OptionKind;

pub const PLACEHOLDERS: &[&str] = &["memory_mb", "heap_mb", "disk_mb", "cpu_percent", "port", "server_name"];

static SLUG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9]+(-[a-z0-9]+)*$").unwrap());
static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z][A-Z0-9_]*$").unwrap());
static IMAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9]+([._/-][a-z0-9]+)*(:[A-Za-z0-9_][A-Za-z0-9_.-]{0,127})?$").unwrap());
static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\{(.*?)\}\}").unwrap());

pub fn check(file: &TemplateFile) -> Vec<Problem> {
    let mut problems = Problems::default();

    if !SLUG.is_match(&file.slug) || file.slug.len() > 64 {
        problems.add(
            "slug",
            "Use up to 64 lowercase letters, digits, and single dashes, such as `minecraft-java`.",
        );
    }
    problems.length("name", &file.name, 1, 100);
    problems.optional_length("description", file.description.as_deref(), 500);
    problems.optional_length("notes", file.notes.as_deref(), 2000);
    if let Some(source) = &file.source
        && !is_web_url(source)
    {
        problems.add(
            "source",
            "Use an http:// or https:// link to the image's documentation.",
        );
    }

    problems.image("image", &file.image);
    for (index, choice) in file.images.iter().enumerate() {
        problems.length(format!("images.{index}.label"), &choice.label, 1, 100);
        problems.image(format!("images.{index}.image"), &choice.image);
    }

    problems.optional_length("startup", file.startup.as_deref(), 1000);
    if let super::Stop::Command(command) = &file.stop
        && command.trim().is_empty()
    {
        problems.add(
            "stop.command",
            "Give the console command that stops the game, or use `{ \"signal\": \"SIGTERM\" }`.",
        );
    }
    if let Some(pattern) = &file.ready_pattern
        && let Err(error) = Regex::new(pattern)
    {
        problems.add(
            "ready_pattern",
            format!("This isn't a valid regular expression: {error}"),
        );
    }

    if file.port.container == 0 {
        problems.add("port.container", "The port must be between 1 and 65535.");
    }
    if let Some(env) = &file.port.env
        && !KEY.is_match(env)
    {
        problems.add("port.env", "Use an environment variable name in UPPER_SNAKE_CASE.");
    }
    if !file.data_path.starts_with('/') {
        problems.add(
            "data_path",
            "Use an absolute path inside the container, such as `/data`.",
        );
    }

    if let Some(container) = &file.container {
        for (index, capability) in container.capabilities.iter().enumerate() {
            if container.capabilities[..index].contains(capability) {
                problems.add(
                    format!("container.capabilities.{index}"),
                    "This capability is listed twice.",
                );
            }
        }
    }

    let mut keys = HashSet::new();
    for (index, variable) in file.variables.iter().enumerate() {
        let path = format!("variables.{index}");

        if !keys.insert(variable.key.as_str()) {
            problems.add(format!("{path}.key"), format!("`{}` is declared twice.", variable.key));
        }
        if file.port.env.as_deref() == Some(variable.key.as_str()) {
            problems.add(
                format!("{path}.key"),
                format!(
                    "`{}` is `port.env`, which the runtime sets to the server's port, so leave it out.",
                    variable.key
                ),
            );
        }

        check_variable(&mut problems, &path, variable);
    }

    problems.0
}

fn check_variable(problems: &mut Problems, path: &str, variable: &Variable) {
    if !KEY.is_match(&variable.key) {
        problems.add(
            format!("{path}.key"),
            "Use an environment variable name in UPPER_SNAKE_CASE.",
        );
    }
    problems.length(format!("{path}.label"), &variable.label, 1, 100);
    problems.optional_length(format!("{path}.description"), variable.description.as_deref(), 300);

    for placeholder in PLACEHOLDER.captures_iter(&variable.default) {
        let name = &placeholder[1];
        if !PLACEHOLDERS.contains(&name) {
            problems.add(
                format!("{path}.default"),
                format!(
                    "`{{{{{name}}}}}` isn't a placeholder. Use {}.",
                    PLACEHOLDERS
                        .iter()
                        .map(|known| format!("`{{{{{known}}}}}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            );
        }
    }

    if let Some(choices) = &variable.choices {
        check_choices(problems, path, variable, choices);
    }

    if let Some(option) = &variable.order_option {
        match &variable.choices {
            None => problems.add(
                format!("{path}.order_option"),
                "An order option needs `choices` for the customer to pick from.",
            ),
            Some(choices) if option.display == OptionKind::Toggle && choices.len() != 2 => problems.add(
                format!("{path}.order_option.display"),
                "A toggle needs exactly two choices: the first is off, the second on.",
            ),
            Some(_) => {}
        }
        problems.optional_length(format!("{path}.order_option.label"), option.label.as_deref(), 100);
        problems.optional_length(format!("{path}.order_option.hint"), option.hint.as_deref(), 300);
    }
}

fn check_choices(problems: &mut Problems, path: &str, variable: &Variable, choices: &[super::Choice]) {
    if choices.is_empty() {
        problems.add(
            format!("{path}.choices"),
            "List at least one choice, or leave `choices` out.",
        );
        return;
    }

    let mut values = HashSet::new();
    for (index, choice) in choices.iter().enumerate() {
        let choice_path = format!("{path}.choices.{index}");

        problems.length(format!("{choice_path}.label"), &choice.label, 1, 100);
        if !values.insert(choice.value.as_str()) {
            problems.add(
                format!("{choice_path}.value"),
                format!("`{}` is listed twice.", choice.value),
            );
        }
        // Choices are enforced through an `in:` rule, which splits on these...
        if choice.value.contains([',', '|']) {
            problems.add(format!("{choice_path}.value"), "A choice can't contain `,` or `|`.");
        }
    }

    if !values.contains(variable.default.as_str()) {
        problems.add(
            format!("{path}.default"),
            format!("`{}` isn't one of the choices.", variable.default),
        );
    }
}

fn is_web_url(url: &str) -> bool {
    ["https://", "http://"].iter().any(|scheme| {
        url.strip_prefix(scheme)
            .is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
    })
}

#[derive(Default)]
struct Problems(Vec<Problem>);

impl Problems {
    fn add(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.0.push(Problem::new(path, message));
    }

    fn length(&mut self, path: impl Into<String>, value: &str, min: usize, max: usize) {
        let length = value.chars().count();

        if length < min {
            self.add(path, "This can't be empty.");
        } else if length > max {
            self.add(path, format!("Use at most {max} characters."));
        }
    }

    fn optional_length(&mut self, path: impl Into<String>, value: Option<&str>, max: usize) {
        if let Some(value) = value {
            self.length(path, value, 0, max);
        }
    }

    fn image(&mut self, path: impl Into<String>, image: &str) {
        if !IMAGE.is_match(image) {
            self.add(path, "Use an image reference such as `itzg/minecraft-server:java21`.");
        }
    }
}
