use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::game_template_previews::problems;
use crate::http::handlers::admin::game_templates;
use crate::models::{AdminPolicy, GameTemplate};
use crate::templates;

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct TemplateImport {
    /// The file's JSON text.
    #[validate(required, max_length(262_144))]
    pub template: String,
}

/// Creates the template, or updates the one with the file's slug.
pub async fn store(Valid(input): Valid<TemplateImport>) -> laravel::Result<Redirect> {
    let file = templates::parse(&input.template).map_err(problems)?;
    let exists = GameTemplate::query()
        .filter(GameTemplate::slug.eq(&file.slug))
        .exists()
        .await?;

    let template = templates::save(&file).await?;

    let message = if exists {
        format!("{} was updated.", template.name)
    } else {
        format!("{} was imported.", template.name)
    };
    inertia::flash("success", message)?;

    Ok(redirect!(game_templates::index))
}
