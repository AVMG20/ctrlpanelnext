//! The startup tab: the server's template variables and image. Customers change the variables the
//! template lets them edit, an install-time option whose every choice costs the same (D10, which
//! reinstalls), and the image among the template's own (SEC-9). Changes apply on the next start.

use std::collections::BTreeMap;

use laravel::db::Json;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::http::handlers::servers::ServerSummary;
use crate::models::{
    DockerImage, GameTemplate, Product, ProductOption, Server, ServerPolicy, TemplateVariable, User, VariableChoice,
};
use crate::runtime::{self, environment};

/// A template variable as the startup tab shows it.
#[derive(Serialize)]
struct Variable {
    key: String,
    label: String,
    description: Option<String>,
    /// `None` for a secret the customer can't change.
    value: Option<String>,
    editable: bool,
    secret: bool,
    required: bool,
    choices: Vec<VariableChoice>,
    /// An install-time option: changing it reinstalls the server.
    reinstalls: bool,
}

pub async fn show(user: Authenticated<User>, server: Server) -> laravel::Result<Page> {
    user.authorize(ServerPolicy::view, &server).await?;

    let template = GameTemplate::find_or_fail(server.game_template_id).await?;
    let options = changeable_options(&server, &template).await?;
    let variables = template
        .variables
        .iter()
        .filter(|variable| template.port_env.as_deref() != Some(variable.key.as_str()))
        .map(|variable| describe(&server, variable, options.get(&variable.key)))
        .collect::<Vec<_>>();
    let images = images(&template);
    let image = server.image.clone();
    let startup_command = startup_command(&server, &template);
    let restart_required = runtime::needs_restart(&server).await?;
    let server = ServerSummary::load(server).await?;

    Ok(inertia::render(
        "Server/Startup",
        props! { server, variables, images, image, startup_command, restart_required },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct StartupChanges {
    /// Blank values arrive as `null`, clearing an optional variable.
    #[serde(default)]
    pub environment: BTreeMap<String, Option<String>>,
    pub image: Option<String>,
}

pub async fn update(
    user: Authenticated<User>,
    mut server: Server,
    Valid(input): Valid<StartupChanges>,
) -> laravel::Result<Redirect> {
    user.authorize(ServerPolicy::update, &server).await?;

    let template = GameTemplate::find_or_fail(server.game_template_id).await?;
    let options = changeable_options(&server, &template).await?;
    let changes: BTreeMap<String, String> = input
        .environment
        .into_iter()
        .map(|(key, value)| (key, value.unwrap_or_default()))
        .filter(|(key, value)| server.environment.get(key) != Some(value))
        .collect();
    let (option_changes, variable_changes): (BTreeMap<_, _>, BTreeMap<_, _>) =
        changes.into_iter().partition(|(key, _)| options.contains_key(key));

    let fixed = variable_changes.keys().find(|key| {
        template.port_env.as_deref() == Some(key.as_str())
            || template
                .variables
                .iter()
                .any(|variable| variable.key == **key && variable.order_option.is_some())
    });
    if let Some(key) = fixed {
        return Err(InvalidInput::new()
            .with(format!("environment.{key}"), "This setting can't be changed.")
            .into());
    }
    environment::validate_changes(&template, &variable_changes)?;

    let mut errors = InvalidInput::new();
    let mut configuration = server.configuration.0.clone();
    for (key, value) in &option_changes {
        let choice = options[key].iter().find(|choice| choice.value == *value);
        let chosen = configuration.options.iter_mut().find(|option| option.env_key == *key);

        match (choice, chosen) {
            (Some(choice), Some(chosen)) => {
                chosen.label.clone_from(&choice.label);
                chosen.value.clone_from(&choice.value);
                chosen.product_option_value_id = choice.id;
            }
            _ => {
                errors.add(format!("environment.{key}"), "Choose one of the listed options.");
            }
        }
    }

    let image = input.image.filter(|image| *image != server.image);
    if let Some(image) = &image
        && !images(&template).iter().any(|allowed| allowed.image == *image)
    {
        errors.add("image", "Choose one of the listed images.");
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    if option_changes.is_empty() && variable_changes.is_empty() && image.is_none() {
        inertia::flash("info", "Nothing changed.")?;
        return Ok(Redirect::back());
    }

    let mut values = server.environment.0.clone();
    values.extend(variable_changes);
    values.extend(option_changes.clone());

    update!(server {
        environment: Json(values),
        configuration: Json(configuration),
        image: image.unwrap_or_else(|| server.image.clone()),
    })
    .await?;

    if option_changes.is_empty() {
        runtime::changed_startup(&server).await?;
        inertia::flash("success", "Startup settings saved. Restart the server to apply them.")?;
    } else {
        runtime::reinstall(&mut server, true).await?;
        inertia::flash("success", "Saved. The server is reinstalling with your files kept.")?;
    }

    Ok(Redirect::back())
}

/// A sold choice of an install-time option.
struct Choice {
    id: u64,
    value: String,
    label: String,
}

/// The install-time options this server may still change, with the choices it may pick: those its
/// product sells at one price for every choice (D10), so changing never changes the price.
async fn changeable_options(
    server: &Server,
    template: &GameTemplate,
) -> laravel::Result<BTreeMap<String, Vec<Choice>>> {
    let Some(product) = server.product_id else {
        return Ok(BTreeMap::new());
    };
    let Some(product) = Product::find(product).await? else {
        return Ok(BTreeMap::new());
    };

    let options = ProductOption::for_product(&product).await?;
    let changeable = options.into_iter().filter_map(|option| {
        let is_order_option = template
            .variables
            .iter()
            .any(|variable| variable.key == option.env_key && variable.order_option.is_some());
        let chosen = server
            .configuration
            .options
            .iter()
            .find(|chosen| chosen.product_option_id == option.id)?;
        let sold = option.sold_values().collect::<Vec<_>>();
        let one_price = sold.iter().all(|value| value.price_per_month == chosen.price_per_month);

        (is_order_option && option.is_offered && sold.len() > 1 && one_price).then(|| {
            let choices = sold
                .iter()
                .map(|value| Choice {
                    id: value.id,
                    value: value.value.clone(),
                    label: value.label.clone(),
                })
                .collect();
            (option.env_key.clone(), choices)
        })
    });

    Ok(changeable.collect())
}

fn describe(server: &Server, variable: &TemplateVariable, option: Option<&Vec<Choice>>) -> Variable {
    let editable = option.is_some() || (variable.user_editable && variable.order_option.is_none());
    let value = server
        .environment
        .get(&variable.key)
        .cloned()
        .unwrap_or_else(|| variable.default.clone());
    let choices = match option {
        Some(choices) => choices
            .iter()
            .map(|choice| VariableChoice {
                value: choice.value.clone(),
                label: choice.label.clone(),
            })
            .collect(),
        None => variable.choices.clone(),
    };
    let required = variable
        .rules
        .as_deref()
        .is_some_and(|rules| rules.split('|').any(|rule| rule.trim() == "required"));

    Variable {
        key: variable.key.clone(),
        label: variable.label.clone(),
        description: variable.description.clone(),
        value: (editable || !variable.secret).then_some(value),
        editable,
        secret: variable.secret,
        required,
        choices,
        reinstalls: option.is_some(),
    }
}

/// The template's images: its own first, then its alternatives.
fn images(template: &GameTemplate) -> Vec<DockerImage> {
    let mut images = vec![DockerImage {
        label: "Default".into(),
        image: template.docker_image.clone(),
    }];
    images.extend(
        template
            .docker_images
            .iter()
            .filter(|image| image.image != template.docker_image)
            .cloned(),
    );

    images
}

/// The command the container starts with, secrets masked, when the template sets one.
fn startup_command(server: &Server, template: &GameTemplate) -> Option<String> {
    let command = template
        .startup_command
        .as_deref()
        .map(str::trim)
        .filter(|command| !command.is_empty())?;
    let mut shown = server.environment.0.clone();
    for variable in template.variables.iter().filter(|variable| variable.secret) {
        shown.insert(variable.key.clone(), "••••••".into());
    }

    environment::startup_arguments(command, &shown)
        .ok()
        .map(|arguments| arguments.join(" "))
}
