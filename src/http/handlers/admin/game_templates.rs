use laravel::inertia::{self, Page, props};

use crate::models::GameTemplate;

pub async fn index() -> laravel::Result<Page> {
    let game_templates = GameTemplate::query().order_by(GameTemplate::name).get().await?;

    Ok(inertia::render("Admin/GameTemplates/Index", props! { game_templates }))
}
