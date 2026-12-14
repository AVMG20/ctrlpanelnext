//! Container environment checks. Template variables carry Laravel-style rule strings such as
//! `required|in:easy,normal,hard`; customer values are checked against them, and every value that
//! reaches a container is free of control characters so it can't smuggle extra lines into the
//! config files images render from their environment.

use std::collections::BTreeMap;

use laravel::validation::InvalidInput;
use regex::Regex;

use crate::models::{GameTemplate, TemplateVariable};

const MAX_VALUE_LENGTH: usize = 4096;

/// Checks the values a customer wants to change: each must name a variable they may edit and
/// satisfy its rules. Errors are keyed `environment.<KEY>`.
pub fn validate_changes(template: &GameTemplate, changes: &BTreeMap<String, String>) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();

    for (key, value) in changes {
        let field = format!("environment.{key}");
        let variable = template.variables.iter().find(|variable| variable.key == *key);

        match variable {
            Some(variable) if variable.user_editable => {
                if let Err(message) = check(variable, value) {
                    errors.add(field, message);
                }
            }
            _ => {
                errors.add(field, "This setting can't be changed.");
            }
        }
    }

    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

/// Checks one value against a variable's rules and the rules every container value follows.
pub fn check(variable: &TemplateVariable, value: &str) -> Result<(), String> {
    check_value(value)?;

    let rules = parse_rules(variable.rules.as_deref().unwrap_or_default())?;
    let numeric = rules.iter().any(|rule| matches!(rule, Rule::Integer | Rule::Numeric));

    if value.is_empty() {
        return if rules.iter().any(|rule| matches!(rule, Rule::Required)) {
            Err(format!("{} is required.", variable.label))
        } else {
            Ok(())
        };
    }

    for rule in &rules {
        if let Some(problem) = rule.violation(value, numeric) {
            return Err(format!("{} {problem}.", variable.label));
        }
    }

    Ok(())
}

/// Rejects what no container value may contain, wherever it came from.
pub fn check_value(value: &str) -> Result<(), String> {
    if value.len() > MAX_VALUE_LENGTH {
        return Err(format!("Values may be at most {MAX_VALUE_LENGTH} characters."));
    }

    if value.chars().any(char::is_control) {
        return Err("Values can't contain line breaks or control characters.".into());
    }

    Ok(())
}

/// Environment variable names, as POSIX shells and Docker accept them.
pub fn is_valid_key(key: &str) -> bool {
    let mut chars = key.chars();

    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|char| char.is_ascii_alphanumeric() || char == '_')
        && key.len() <= 128
}

/// Parses a rule string, rejecting rules the runtime doesn't know so admins catch typos when
/// they save a template.
pub fn parse_rules(rules: &str) -> Result<Vec<Rule>, String> {
    rules
        .split('|')
        .map(str::trim)
        .filter(|rule| !rule.is_empty())
        .map(Rule::parse)
        .collect()
}

#[derive(Clone, Debug)]
pub enum Rule {
    Required,
    Nullable,
    String,
    Integer,
    Numeric,
    Boolean,
    AlphaNum,
    AlphaDash,
    In(Vec<String>),
    NotIn(Vec<String>),
    Min(f64),
    Max(f64),
    Between(f64, f64),
    Regex(Regex),
}

impl Rule {
    fn parse(rule: &str) -> Result<Self, String> {
        let (name, argument) = rule.split_once(':').unwrap_or((rule, ""));
        let list = || argument.split(',').map(str::to_owned).collect::<Vec<_>>();
        let number = |value: &str| {
            value
                .trim()
                .parse::<f64>()
                .map_err(|_| format!("The `{rule}` rule needs a number."))
        };

        Ok(match name {
            "required" => Self::Required,
            "nullable" => Self::Nullable,
            "string" => Self::String,
            "integer" => Self::Integer,
            "numeric" => Self::Numeric,
            "boolean" => Self::Boolean,
            "alpha_num" => Self::AlphaNum,
            "alpha_dash" => Self::AlphaDash,
            "in" => Self::In(list()),
            "not_in" => Self::NotIn(list()),
            "min" => Self::Min(number(argument)?),
            "max" => Self::Max(number(argument)?),
            "between" => {
                let (low, high) = argument
                    .split_once(',')
                    .ok_or_else(|| format!("The `{rule}` rule needs two numbers."))?;
                Self::Between(number(low)?, number(high)?)
            }
            "regex" => {
                let pattern = argument.strip_prefix('/').and_then(|rest| rest.strip_suffix('/'));
                let pattern = pattern.unwrap_or(argument);
                Self::Regex(Regex::new(pattern).map_err(|_| format!("The `{rule}` rule isn't a valid pattern."))?)
            }
            _ => return Err(format!("`{name}` isn't a supported rule.")),
        })
    }

    fn violation(&self, value: &str, numeric: bool) -> Option<String> {
        let size = || {
            if numeric {
                value.parse::<f64>().unwrap_or(f64::NAN)
            } else {
                value.chars().count() as f64
            }
        };
        let unit = if numeric { "" } else { " characters" };

        match self {
            Self::Required | Self::Nullable | Self::String => None,
            Self::Integer => value.parse::<i64>().is_err().then(|| "must be a whole number".into()),
            Self::Numeric => value.parse::<f64>().is_err().then(|| "must be a number".into()),
            Self::Boolean => (!matches!(value, "true" | "false" | "1" | "0")).then(|| "must be true or false".into()),
            Self::AlphaNum => {
                (!value.chars().all(char::is_alphanumeric)).then(|| "may only contain letters and numbers".into())
            }
            Self::AlphaDash => (!value.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_'))
                .then(|| "may only contain letters, numbers, dashes, and underscores".into()),
            Self::In(choices) => (!choices.iter().any(|choice| choice == value))
                .then(|| format!("must be one of: {}", choices.join(", "))),
            Self::NotIn(choices) => choices
                .iter()
                .any(|choice| choice == value)
                .then(|| "isn't allowed".into()),
            Self::Min(min) => (size() < *min || size().is_nan()).then(|| format!("must be at least {min}{unit}")),
            Self::Max(max) => (size() > *max || size().is_nan()).then(|| format!("may be at most {max}{unit}")),
            Self::Between(low, high) => {
                (!(*low..=*high).contains(&size())).then(|| format!("must be between {low} and {high}{unit}"))
            }
            Self::Regex(pattern) => (!pattern.is_match(value)).then(|| "has an invalid format".into()),
        }
    }
}

/// Splits a startup command into exec arguments, honoring quotes and backslash escapes but never
/// expanding anything. Placeholders like `{{SERVER_JARFILE}}` are filled per argument afterwards,
/// so a value can never add arguments or reach a shell.
pub fn startup_arguments(command: &str, environment: &BTreeMap<String, String>) -> Result<Vec<String>, String> {
    split(command)?
        .into_iter()
        .map(|argument| fill(&argument, environment))
        .collect()
}

fn split(command: &str) -> Result<Vec<String>, String> {
    let mut arguments = Vec::new();
    let mut current = String::new();
    let mut in_argument = false;
    let mut quote = None;
    let mut chars = command.chars();

    while let Some(char) = chars.next() {
        match (quote, char) {
            (Some(open), char) if char == open => quote = None,
            (Some('"'), '\\') => current.push(chars.next().ok_or("The startup command ends with `\\`.")?),
            (Some(_), char) => current.push(char),
            (None, '\'' | '"') => {
                quote = Some(char);
                in_argument = true;
            }
            (None, '\\') => {
                current.push(chars.next().ok_or("The startup command ends with `\\`.")?);
                in_argument = true;
            }
            (None, char) if char.is_whitespace() => {
                if in_argument {
                    arguments.push(std::mem::take(&mut current));
                    in_argument = false;
                }
            }
            (None, char) => {
                current.push(char);
                in_argument = true;
            }
        }
    }

    if quote.is_some() {
        return Err("The startup command has an unclosed quote.".into());
    }

    if in_argument {
        arguments.push(current);
    }

    Ok(arguments)
}

fn fill(argument: &str, environment: &BTreeMap<String, String>) -> Result<String, String> {
    let mut filled = String::with_capacity(argument.len());
    let mut rest = argument;

    while let Some(start) = rest.find("{{") {
        let Some(length) = rest[start + 2..].find("}}") else {
            break;
        };
        let key = rest[start + 2..start + 2 + length].trim();
        let value = environment
            .get(key)
            .ok_or_else(|| format!("The startup command uses `{key}`, which the template doesn't define."))?;

        filled.push_str(&rest[..start]);
        filled.push_str(value);
        rest = &rest[start + 2 + length + 2..];
    }

    filled.push_str(rest);

    Ok(filled)
}
