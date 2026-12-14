use std::collections::BTreeMap;

use app::models::{EnvironmentContext, GameTemplate, Limits, TemplateVariable};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn environments_resolve_defaults_choices_and_placeholders(_app: Application) -> laravel::Result<()> {
    let template = create!(GameTemplate::factory() {
        port_env: "SERVER_PORT",
        variables: Json(vec![
            variable("EULA", "TRUE"),
            variable("TYPE", "PAPER"),
            variable("MEMORY", "{{heap_mb}}M"),
            variable("MOTD", "{{server_name}} on {{port}}"),
        ]),
    })
    .await?;
    let limits = Limits {
        memory_mb: 4096,
        cpu_percent: 200,
        disk_mb: 10_240,
        ..Limits::default()
    };
    let chosen = BTreeMap::from([("TYPE".to_owned(), "FABRIC".to_owned())]);

    let environment = template.environment(
        &chosen,
        &EnvironmentContext {
            limits: &limits,
            port: 25_570,
            server_name: "Survival",
        },
    );

    assert_eq!(environment["EULA"], "TRUE");
    assert_eq!(environment["TYPE"], "FABRIC");
    assert_eq!(environment["MEMORY"], "3481M");
    assert_eq!(environment["MOTD"], "Survival on 25570");
    assert_eq!(environment["SERVER_PORT"], "25570");

    Ok(())
}

fn variable(key: &str, default: &str) -> TemplateVariable {
    TemplateVariable {
        key: key.into(),
        label: key.into(),
        description: None,
        default: default.into(),
        user_editable: false,
        rules: None,
        ..TemplateVariable::default()
    }
}
