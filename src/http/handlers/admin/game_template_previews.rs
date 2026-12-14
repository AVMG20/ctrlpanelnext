//! Checks a template file before it is imported and shows what importing it would change.

use std::time::{Duration, Instant};

use laravel::http::client;
use laravel::prelude::*;
use laravel::stream::TryStreamExt;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::models::{AdminPolicy, Capability, GameTemplate, Product};
use crate::templates::{self, Problem, TemplateFile};

/// The largest template file accepted, pasted or downloaded.
const MAX_TEMPLATE_BYTES: usize = 256 * 1024;

const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15);

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct TemplateSource {
    /// The file's JSON text, uploaded or pasted.
    #[validate(max_length(262_144))]
    pub template: Option<String>,
    #[validate(url("https").message("Use an https:// link to the raw file."), max_length(2048))]
    pub url: Option<String>,
}

pub async fn store(Valid(input): Valid<TemplateSource>) -> laravel::Result<Json<ImportPreview>> {
    let source = match (input.template, input.url) {
        (Some(template), _) => template,
        (None, Some(url)) => download(&url).await?,
        (None, None) => return Err(invalid("template", "Choose a file, paste a template, or enter a link.")),
    };
    let file = templates::parse(&source).map_err(problems)?;

    Ok(Json(ImportPreview::new(file, source).await?))
}

/// Turns a file's problems into validation errors keyed by their path in the file.
pub fn problems(problems: Vec<Problem>) -> laravel::Error {
    let mut errors = InvalidInput::new();

    for problem in problems {
        let field = if problem.path.is_empty() {
            "template".to_owned()
        } else {
            problem.path
        };
        errors.add(field, problem.message);
    }

    errors.into()
}

/// What importing the file does, for the admin to confirm.
#[derive(Serialize)]
pub struct ImportPreview {
    /// The file's text, so a downloaded file is imported exactly as previewed.
    template: String,
    name: String,
    slug: String,
    description: Option<String>,
    image: String,
    images: usize,
    variables: usize,
    editable: usize,
    order_options: Vec<OrderOptionPreview>,
    run_as_root: bool,
    capabilities: Vec<Capability>,
    existing: Option<ExistingTemplate>,
    /// Offered product options the file no longer has as order options, which importing removes.
    orphaned_options: Vec<String>,
}

#[derive(Serialize)]
struct OrderOptionPreview {
    label: String,
    choices: usize,
    required: bool,
}

#[derive(Serialize)]
struct ExistingTemplate {
    id: u64,
    name: String,
    products_count: usize,
}

impl ImportPreview {
    async fn new(file: TemplateFile, source: String) -> laravel::Result<Self> {
        let existing = GameTemplate::query()
            .filter(GameTemplate::slug.eq(&file.slug))
            .first()
            .await?;
        let products = match &existing {
            Some(template) => template.products().with(Product::options).get().await?,
            None => Vec::new(),
        };

        let orphaned_options = products
            .iter()
            .flat_map(|product| {
                product
                    .options
                    .iter()
                    .filter(|option| {
                        option.is_offered && !file.order_options().any(|variable| variable.key == option.env_key)
                    })
                    .map(move |option| format!("{}: {} ({})", product.name, option.name, option.env_key))
            })
            .collect();
        let container = file.container.clone().unwrap_or_default();

        Ok(Self {
            name: file.name.clone(),
            slug: file.slug.clone(),
            description: file.description.clone(),
            image: file.image.clone(),
            images: file.images.len(),
            variables: file.variables.len(),
            editable: file.variables.iter().filter(|variable| variable.editable).count(),
            order_options: file
                .order_options()
                .map(|variable| OrderOptionPreview {
                    label: variable
                        .order_option
                        .as_ref()
                        .and_then(|option| option.label.clone())
                        .unwrap_or_else(|| variable.label.clone()),
                    choices: variable.choices.as_ref().map_or(0, Vec::len),
                    required: variable.order_option.as_ref().is_some_and(|option| option.required),
                })
                .collect(),
            run_as_root: container.run_as_root,
            capabilities: container.capabilities,
            existing: existing.map(|template| ExistingTemplate {
                id: template.id,
                name: template.name,
                products_count: products.len(),
            }),
            orphaned_options,
            template: source,
        })
    }
}

/// Downloads a template over HTTPS, refusing redirects away from HTTPS, slow servers, and files
/// larger than [`MAX_TEMPLATE_BYTES`].
async fn download(url: &str) -> laravel::Result<String> {
    let unreachable = || invalid("url", "The link couldn't be downloaded. Check it and try again.");
    let started = Instant::now();

    let response = client::get(url)
        .timeout(10.seconds())
        .stream()
        .await
        .map_err(|_| unreachable())?;
    if !response.url().starts_with("https://") {
        return Err(invalid("url", "The link redirected away from HTTPS."));
    }
    if !response.successful() {
        return Err(invalid("url", format!("The link answered with {}.", response.status())));
    }

    let mut body = Vec::new();
    let mut chunks = response.chunks();
    while let Some(chunk) = chunks.try_next().await.map_err(|_| unreachable())? {
        body.extend_from_slice(&chunk);

        if body.len() > MAX_TEMPLATE_BYTES {
            return Err(invalid("url", "The file is larger than 256 KB."));
        }
        if started.elapsed() > DOWNLOAD_TIMEOUT {
            return Err(unreachable());
        }
    }

    String::from_utf8(body).map_err(|_| invalid("url", "The file isn't UTF-8 text."))
}

fn invalid(field: &str, message: impl Into<String>) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);

    errors.into()
}
