use laravel::http::Download;

use crate::models::GameTemplate;
use crate::templates::TemplateFile;

/// Downloads the template as a `ctrlpanel-template/1` file that imports back unchanged.
pub async fn show(game_template: GameTemplate) -> Download {
    let file = TemplateFile::from(&game_template);

    Download::new(format!("{}.json", game_template.slug), file.to_json())
}
