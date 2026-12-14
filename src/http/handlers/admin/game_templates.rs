use std::collections::{BTreeMap, BTreeSet};

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::models::{
    AdminPolicy, Capability, GameTemplate, OptionKind, OrderOption, PortProtocol, Product, Server, TemplateVariable,
    VariableChoice,
};
use crate::runtime::environment;
use crate::templates::{self, Console, Container, FORMAT, ImageChoice, Port, Stop, TemplateFile, Variable};

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct TemplateForm {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(required, max_length(64), alpha_dash, ascii)]
    pub slug: String,
    #[validate(max_length(500))]
    pub description: Option<String>,
    #[validate(
        required,
        max_length(255),
        regex(r"\A[a-z0-9][a-z0-9._/-]*(:[A-Za-z0-9_][A-Za-z0-9_.-]{0,127})?(@sha256:[a-f0-9]{64})?\z")
    )]
    pub docker_image: String,
    #[validate(max_items(20))]
    pub docker_images: Vec<ImageForm>,
    #[validate(max_length(1000))]
    pub startup_command: Option<String>,
    #[validate(max_length(255))]
    pub stop_command: Option<String>,
    #[validate(max_length(255))]
    pub ready_pattern: Option<String>,
    #[validate(max_items(100))]
    pub variables: Vec<VariableForm>,
    #[validate(max_length(128))]
    pub port_env: Option<String>,
    #[validate(min_value(1))]
    pub container_port: Option<u16>,
    pub protocol: PortProtocol,
    #[validate(required, max_length(255), regex(r"\A/[A-Za-z0-9._/-]+\z"))]
    pub data_path: String,
    #[serde(default)]
    pub run_as_root: bool,
    #[serde(default)]
    #[validate(distinct)]
    pub capabilities: Vec<Capability>,
    #[serde(default)]
    pub read_only_rootfs: bool,
    #[validate(max_length(255), regex(r"\A[A-Za-z0-9_./-]+\z"))]
    pub console_exec: Option<String>,
    #[validate(max_length(2048))]
    pub source: Option<String>,
    #[validate(max_length(2000))]
    pub notes: Option<String>,
    #[serde(default)]
    pub is_active: bool,
}

#[laravel::input]
pub struct ImageForm {
    #[validate(required, max_length(100))]
    pub label: String,
    #[validate(
        required,
        max_length(255),
        regex(r"\A[a-z0-9][a-z0-9._/-]*(:[A-Za-z0-9_][A-Za-z0-9_.-]{0,127})?(@sha256:[a-f0-9]{64})?\z")
    )]
    pub image: String,
}

#[laravel::input]
pub struct VariableForm {
    #[validate(required, max_length(128))]
    pub key: String,
    #[validate(required, max_length(100))]
    pub label: String,
    #[validate(max_length(300))]
    pub description: Option<String>,
    #[validate(max_length(4096))]
    pub default: Option<String>,
    #[serde(default)]
    pub user_editable: bool,
    #[validate(max_length(1000))]
    pub rules: Option<String>,
    #[serde(default)]
    #[validate(max_items(100))]
    pub choices: Vec<ChoiceForm>,
    #[serde(default)]
    pub secret: bool,
    pub order_option: Option<OrderOptionForm>,
}

#[laravel::input]
pub struct ChoiceForm {
    #[validate(max_length(255))]
    pub value: Option<String>,
    #[validate(required, max_length(100))]
    pub label: String,
}

#[laravel::input]
pub struct OrderOptionForm {
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub display: OptionKind,
    #[validate(max_length(100))]
    pub label: Option<String>,
    #[validate(max_length(300))]
    pub hint: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let game_templates = GameTemplate::query()
        .with_count(GameTemplate::products)
        .order_by(GameTemplate::name)
        .get()
        .await?
        .iter()
        .map(GameTemplateRow::from)
        .collect::<Vec<_>>();

    Ok(inertia::render("Admin/GameTemplates/Index", props! { game_templates }))
}

pub async fn create() -> Page {
    form(None)
}

pub async fn store(Valid(input): Valid<TemplateForm>) -> laravel::Result<Redirect> {
    let file = input.to_file();
    check(&input, &file, None).await?;

    let mut template = templates::save(&file).await?;
    update!(template {
        is_active: input.is_active
    })
    .await?;

    inertia::flash("success", "Game template created.")?;

    Ok(redirect!(index))
}

pub async fn edit(game_template: GameTemplate) -> Page {
    form(Some(game_template))
}

pub async fn update(mut game_template: GameTemplate, Valid(input): Valid<TemplateForm>) -> laravel::Result<Redirect> {
    let file = input.to_file();
    check(&input, &file, Some(&game_template)).await?;

    // `templates::save` matches templates by slug, so a renamed slug moves first.
    if game_template.slug != input.slug {
        update!(game_template { slug: &input.slug }).await?;
    }
    let mut template = templates::save(&file).await?;
    update!(template {
        is_active: input.is_active
    })
    .await?;

    inertia::flash("success", "Game template saved. New and reinstalled servers use it.")?;

    Ok(redirect!(index))
}

pub async fn destroy(game_template: GameTemplate) -> laravel::Result<Redirect> {
    let in_use = Product::query()
        .filter(Product::game_template_id.eq(game_template.id))
        .exists()
        .await?
        || Server::query()
            .filter(Server::game_template_id.eq(game_template.id))
            .exists()
            .await?;

    if in_use {
        inertia::flash(
            "error",
            "Products or servers still use this template. Deactivate it instead.",
        )?;
        return Ok(Redirect::back());
    }

    game_template.delete().await?;
    inertia::flash("success", "Game template deleted.")?;

    Ok(redirect!(index))
}

fn form(game_template: Option<GameTemplate>) -> Page {
    let capabilities = [
        Capability::Chown,
        Capability::DacOverride,
        Capability::Fowner,
        Capability::Fsetid,
        Capability::Kill,
        Capability::Setgid,
        Capability::Setuid,
        Capability::NetBindService,
        Capability::SysNice,
    ];

    inertia::render("Admin/GameTemplates/Form", props! { game_template, capabilities })
}

/// Checks what field rules can't: a unique slug, the template file rules (`templates/README.md`),
/// variable rules and values the runtime accepts, and a startup command whose placeholders all
/// name variables.
async fn check(input: &TemplateForm, file: &TemplateFile, current: Option<&GameTemplate>) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();

    let taken = GameTemplate::query()
        .filter(GameTemplate::slug.eq(&input.slug))
        .filter(GameTemplate::id.ne(current.map_or(0, |template| template.id)))
        .exists()
        .await?;
    if taken {
        errors.add("slug", "Another template already uses this slug.");
    }

    let mut reported = BTreeSet::new();
    for problem in templates::check(file) {
        let field = form_field(&problem.path);
        if reported.insert(field.clone()) {
            errors.add(field, problem.message);
        }
    }

    for (index, variable) in input.variables.iter().enumerate() {
        if let Err(message) = environment::parse_rules(variable.rules.as_deref().unwrap_or_default()) {
            errors.add(format!("variables.{index}.rules"), message);
        }

        if let Err(message) = environment::check_value(variable.default.as_deref().unwrap_or_default()) {
            errors.add(format!("variables.{index}.default"), message);
        }
    }

    if let Some(command) = &input.startup_command {
        let defaults: BTreeMap<String, String> = input
            .variables
            .iter()
            .map(|variable| (variable.key.clone(), variable.default.clone().unwrap_or_default()))
            .chain(input.port_env.iter().map(|key| (key.clone(), String::new())))
            .collect();

        if let Err(message) = environment::startup_arguments(command, &defaults) {
            errors.add("startup_command", message);
        }
    }

    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

/// The form field a template file problem belongs to.
fn form_field(path: &str) -> String {
    let (head, rest) = path.split_once('.').unwrap_or((path, ""));
    let renamed = match (head, rest) {
        ("image", _) => "docker_image".to_owned(),
        ("images", rest) => format!("docker_images.{rest}"),
        ("startup", _) => "startup_command".to_owned(),
        ("stop", _) => "stop_command".to_owned(),
        ("console", _) => "console_exec".to_owned(),
        ("port", "env") => "port_env".to_owned(),
        ("port", "protocol") => "protocol".to_owned(),
        ("port", _) => "container_port".to_owned(),
        ("container", rest) => rest.to_owned(),
        ("variables", rest) => format!("variables.{}", rest.replace(".editable", ".user_editable")),
        _ => path.to_owned(),
    };

    if renamed.is_empty() { "slug".to_owned() } else { renamed }
}

impl TemplateForm {
    /// The form as a template file, so it is checked and saved exactly like an imported one.
    fn to_file(&self) -> TemplateFile {
        let container = Container {
            run_as_root: self.run_as_root,
            capabilities: self.capabilities.clone(),
            read_only_rootfs: self.read_only_rootfs,
        };

        TemplateFile {
            schema: None,
            format: FORMAT.into(),
            slug: self.slug.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            notes: self.notes.clone(),
            source: self.source.clone(),
            image: self.docker_image.clone(),
            images: self
                .docker_images
                .iter()
                .map(|image| ImageChoice {
                    label: image.label.clone(),
                    image: image.image.clone(),
                })
                .collect(),
            startup: self.startup_command.clone(),
            stop: match self.stop_command.as_deref().map(str::trim) {
                Some(command) if !command.is_empty() => Stop::Command(command.to_owned()),
                _ => Stop::default(),
            },
            ready_pattern: self.ready_pattern.clone(),
            console: self.console_exec.clone().map(|exec| Console { exec: Some(exec) }),
            port: Port {
                container: self.container_port.unwrap_or_default(),
                protocol: self.protocol,
                env: self.port_env.clone(),
            },
            data_path: self.data_path.clone(),
            container: (container != Container::default()).then_some(container),
            variables: self
                .variables
                .iter()
                .map(|variable| Variable::from(&variable.to_template_variable()))
                .collect(),
        }
    }
}

impl VariableForm {
    fn to_template_variable(&self) -> TemplateVariable {
        TemplateVariable {
            key: self.key.clone(),
            label: self.label.clone(),
            description: self.description.clone(),
            default: self.default.clone().unwrap_or_default(),
            user_editable: self.user_editable,
            rules: self.rules.clone(),
            choices: self
                .choices
                .iter()
                .map(|choice| VariableChoice {
                    value: choice.value.clone().unwrap_or_default(),
                    label: choice.label.clone(),
                })
                .collect(),
            secret: self.secret,
            order_option: self.order_option.as_ref().map(|option| OrderOption {
                required: option.required,
                display: option.display,
                label: option.label.clone(),
                hint: option.hint.clone(),
            }),
        }
    }
}

#[derive(Serialize)]
struct GameTemplateRow {
    id: u64,
    name: String,
    slug: String,
    description: Option<String>,
    docker_image: String,
    protocol: PortProtocol,
    run_as_root: bool,
    capabilities: Vec<Capability>,
    read_only_rootfs: bool,
    is_active: bool,
    products_count: u64,
}

impl From<&GameTemplate> for GameTemplateRow {
    fn from(template: &GameTemplate) -> Self {
        Self {
            id: template.id,
            name: template.name.clone(),
            slug: template.slug.clone(),
            description: template.description.clone(),
            docker_image: template.docker_image.clone(),
            protocol: template.protocol,
            run_as_root: template.run_as_root,
            capabilities: template.capabilities.to_vec(),
            read_only_rootfs: template.read_only_rootfs,
            is_active: template.is_active,
            products_count: template.products.count(),
        }
    }
}
