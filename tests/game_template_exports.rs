use app::models::{GameTemplate, User};
use app::templates;
use laravel::testing::prelude::*;

const MINECRAFT_JAVA: &str = include_str!("../templates/minecraft-java.json");

#[laravel::test]
async fn exports_download_a_file_that_imports_back_unchanged(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let file = templates::parse(MINECRAFT_JAVA).unwrap();
    let template = templates::save(&file).await?;

    let response = app
        .get(format!("/admin/game-templates/{}/export", template.id))
        .acting_as(&admin)
        .await;
    response.assert_ok().assert_download("minecraft-java.json");

    assert_eq!(templates::parse_file("minecraft-java.json", &response.text()), Ok(file));

    app.post("/admin/game-template-imports")
        .acting_as(&admin)
        .form([("template", response.text())])
        .await
        .assert_redirect_to("/admin/game-templates");

    let reimported = GameTemplate::find_or_fail(template.id).await?;
    assert_eq!(reimported.variables, template.variables);
    assert_eq!(reimported.capabilities, template.capabilities);
    assert_eq!(reimported.stop_command, template.stop_command);

    Ok(())
}

#[laravel::test]
async fn customers_cannot_export_templates(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let template = GameTemplate::factory().create().await?;

    app.get(format!("/admin/game-templates/{}/export", template.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    Ok(())
}
