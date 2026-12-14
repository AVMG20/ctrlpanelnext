use std::fs;
use std::path::Path;

use app::billing::Credits;
use app::models::{ChoiceTerms, GameTemplate, OptionTerms, Product, ProductOption};
use app::templates::{self, BUNDLED, Problem, TemplateFile};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

#[test]
fn every_file_in_the_templates_folder_is_valid() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
    let mut names = Vec::new();

    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }

        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let source = fs::read_to_string(&path).unwrap();
        if let Err(problems) = templates::parse_file(&name, &source) {
            panic!("templates/{name} has problems:\n{}", list(&problems));
        }
        names.push(name);
    }

    names.sort();
    let bundled: Vec<&str> = BUNDLED.iter().map(|(name, _)| *name).collect();
    assert_eq!(bundled, names, "the build embeds every template file");
    assert!(names.len() >= 5);
}

#[test]
fn bundled_templates_have_unique_slugs() {
    let files = templates::bundled().unwrap();
    let mut slugs: Vec<&str> = files.iter().map(|file| file.slug.as_str()).collect();
    slugs.sort_unstable();
    slugs.dedup();

    assert_eq!(slugs.len(), files.len());
}

#[laravel::test]
async fn every_bundled_template_survives_saving_and_exporting(_app: Application) -> laravel::Result<()> {
    for file in templates::bundled()? {
        let template = templates::save(&file).await?;
        let exported = TemplateFile::from(&GameTemplate::find_or_fail(template.id).await?);

        assert_eq!(exported, file, "{} round-trips", file.slug);
        assert_eq!(templates::parse(&exported.to_json()), Ok(file));
    }

    Ok(())
}

#[laravel::test]
async fn saved_templates_keep_what_the_runtime_needs(_app: Application) -> laravel::Result<()> {
    let file = bundled("terraria-tmodloader");
    let template = templates::save(&file).await?;

    assert_eq!(template.stop_command, "", "SIGTERM is an empty stop command");
    assert_eq!(template.console_exec.as_deref(), Some("inject"));
    assert!(template.run_as_root);
    assert_eq!(template.capabilities.len(), 3);
    assert_eq!(template.port_env, None);
    assert_eq!(template.container_port, Some(7777));

    let size = template
        .variables
        .iter()
        .find(|variable| variable.key == "TMOD_WORLDSIZE")
        .unwrap();
    assert_eq!(size.rules.as_deref(), Some("required|in:1,2,3"));
    assert_eq!(size.choices.len(), 3);
    assert!(size.order_option.as_ref().is_some_and(|option| option.required));

    let password = template
        .variables
        .iter()
        .find(|variable| variable.key == "TMOD_PASS")
        .unwrap();
    assert!(password.secret && password.user_editable);
    assert_eq!(password.rules.as_deref(), Some("max:32"));

    Ok(())
}

#[test]
fn a_valid_example_has_no_problems() {
    assert_eq!(parse(example()).map(|file| file.slug), Ok("my-game".to_owned()));
}

#[test]
fn files_must_be_json_objects() {
    assert_eq!(paths(templates::parse("{ \"format\": ")), [""]);
    assert_eq!(paths(templates::parse("[]")), [""]);
}

#[test]
fn other_formats_are_refused_before_anything_else() {
    let mut file = example();
    file["format"] = "ctrlpanel-template/2".into();
    file["slug"] = "Not A Slug".into();
    assert_eq!(paths(parse(file)), ["format"]);

    let mut file = example();
    file.as_object_mut().unwrap().remove("format");
    assert_eq!(paths(parse(file)), ["format"]);
}

#[test]
fn unknown_and_missing_fields_are_named() {
    let mut file = example();
    file["colour"] = "red".into();
    assert_eq!(paths(parse(file)), ["colour"]);

    let mut file = example();
    file["port"]["protocol"] = "sctp".into();
    assert_eq!(paths(parse(file)), ["port.protocol"]);

    let mut file = example();
    file["stop"] = json!({ "signal": "SIGKILL" });
    assert_eq!(paths(parse(file)), ["stop.signal"]);
}

#[test]
fn each_broken_variable_is_reported() {
    let mut file = example();
    file["variables"][0].as_object_mut().unwrap().remove("label");
    file["variables"][1]["editable"] = "yes".into();

    assert_eq!(paths(parse(file)), ["variables.0.label", "variables.1.editable"]);
}

#[test]
fn slugs_are_lowercase_words_and_match_the_file_name() {
    let mut file = example();
    file["slug"] = "My_Game".into();
    assert_eq!(paths(parse(file)), ["slug"]);

    let source = example().to_string();
    assert_eq!(paths(templates::parse_file("other-game.json", &source)), ["slug"]);
    assert!(templates::parse_file("my-game.json", &source).is_ok());
}

#[test]
fn variable_keys_are_unique() {
    let mut file = example();
    file["variables"][1]["key"] = "SERVER_NAME".into();

    assert_eq!(paths(parse(file)), ["variables.1.key"]);
}

#[test]
fn variables_cannot_redeclare_the_port_variable() {
    let mut file = example();
    file["variables"][0]["key"] = "SERVER_PORT".into();

    assert_eq!(paths(parse(file)), ["variables.0.key"]);
}

#[test]
fn defaults_must_be_one_of_the_choices() {
    let mut file = example();
    file["variables"][1]["default"] = "huge".into();

    assert_eq!(paths(parse(file)), ["variables.1.default"]);
}

#[test]
fn defaults_only_use_known_placeholders() {
    let mut file = example();
    file["variables"][0]["default"] = "{{server_name}} with {{ram}}".into();

    let problems = parse(file).unwrap_err();
    assert_eq!(paths(Err(problems.clone())), ["variables.0.default"]);
    assert!(problems[0].message.contains("`{{ram}}`"));
}

#[test]
fn order_options_need_choices() {
    let mut file = example();
    file["variables"][0]["order_option"] = json!({ "required": true });

    assert_eq!(paths(parse(file)), ["variables.0.order_option"]);
}

#[test]
fn toggles_have_exactly_two_choices() {
    let mut file = example();
    file["variables"][1]["order_option"]["display"] = "toggle".into();

    assert_eq!(paths(parse(file)), ["variables.1.order_option.display"]);
}

#[test]
fn choices_are_unique_and_fit_an_in_rule() {
    let mut file = example();
    file["variables"][1]["choices"][1]["value"] = "small".into();
    file["variables"][1]["choices"][2]["value"] = "a,b".into();

    assert_eq!(
        paths(parse(file)),
        ["variables.1.choices.1.value", "variables.1.choices.2.value"]
    );
}

#[test]
fn images_are_registry_references() {
    let mut file = example();
    file["image"] = "Someone/My Game".into();
    file["images"] = json!([{ "label": "Beta", "image": "someone/my-game:beta!" }]);

    assert_eq!(paths(parse(file)), ["image", "images.0.image"]);
}

#[test]
fn ready_patterns_are_regular_expressions() {
    let mut file = example();
    file["ready_pattern"] = "Done (".into();

    assert_eq!(paths(parse(file)), ["ready_pattern"]);
}

#[test]
fn every_problem_is_reported_at_once() {
    let mut file = example();
    file["slug"] = "-".into();
    file["data_path"] = "data".into();
    file["port"]["container"] = 0.into();
    file["variables"][1]["default"] = "huge".into();

    assert_eq!(
        paths(parse(file)),
        ["slug", "port.container", "data_path", "variables.1.default"]
    );
}

fn example() -> Value {
    json!({
        "$schema": "./schema/v1.json",
        "format": "ctrlpanel-template/1",
        "slug": "my-game",
        "name": "My Game",
        "image": "someone/my-game:latest",
        "stop": { "command": "quit" },
        "ready_pattern": "Server is ready",
        "port": { "container": 27015, "protocol": "udp", "env": "SERVER_PORT" },
        "data_path": "/data",
        "variables": [
            { "key": "SERVER_NAME", "label": "Server name", "default": "{{server_name}}", "rules": "required|max:64", "editable": true },
            {
                "key": "WORLD_SIZE",
                "label": "World size",
                "default": "small",
                "choices": [
                    { "value": "small", "label": "Small" },
                    { "value": "medium", "label": "Medium" },
                    { "value": "large", "label": "Large" }
                ],
                "order_option": { "required": true, "display": "radio" }
            }
        ]
    })
}

fn parse(file: Value) -> Result<TemplateFile, Vec<Problem>> {
    templates::parse(&file.to_string())
}

fn paths(result: Result<TemplateFile, Vec<Problem>>) -> Vec<String> {
    result
        .err()
        .unwrap_or_default()
        .into_iter()
        .map(|problem| problem.path)
        .collect()
}

fn bundled(slug: &str) -> TemplateFile {
    templates::bundled()
        .unwrap()
        .into_iter()
        .find(|file| file.slug == slug)
        .unwrap()
}

fn list(problems: &[Problem]) -> String {
    problems.iter().map(|problem| format!("  - {problem}\n")).collect()
}

/// An option as `(env_key, offered, [(value, sold, surcharge units, default)])`.
type OptionSummary<'a> = (&'a str, bool, Vec<(&'a str, bool, i64, bool)>);

#[laravel::test]
async fn updating_a_template_keeps_its_products_options_in_line(_app: Application) -> laravel::Result<()> {
    let template = templates::save(&bundled("minecraft-java")).await?;
    let product = create!(Product::factory() { game_template: &template }).await?;
    ProductOption::sync(
        &product,
        &template,
        &[OptionTerms {
            env_key: "TYPE".into(),
            default: Some("FORGE".into()),
            choices: vec![
                ChoiceTerms {
                    value: "VANILLA".into(),
                    is_offered: Some(false),
                    ..ChoiceTerms::default()
                },
                ChoiceTerms {
                    value: "FORGE".into(),
                    price_per_month: Some(Credits::from_units(1_500)),
                    ..ChoiceTerms::default()
                },
                ChoiceTerms {
                    value: "PURPUR".into(),
                    price_per_month: Some(Credits::from_units(250)),
                    ..ChoiceTerms::default()
                },
            ],
            ..OptionTerms::default()
        }],
    )
    .await?;

    let mut file: Value = serde_json::from_str(&bundled("minecraft-java").to_json())?;
    let variables = file["variables"].as_array_mut().unwrap();
    let software = variables.iter_mut().find(|variable| variable["key"] == "TYPE").unwrap();
    let choices = software["choices"].as_array_mut().unwrap();
    choices.retain(|choice| choice["value"] != "FORGE");
    choices.push(json!({ "value": "QUILT", "label": "Quilt" }));
    for variable in variables.iter_mut() {
        match variable["key"].as_str() {
            Some("VERSION") => _ = variable.as_object_mut().unwrap().remove("order_option"),
            Some("DIFFICULTY") => variable["order_option"] = json!({ "required": false, "display": "select" }),
            Some("ONLINE_MODE") => variable["order_option"] = json!({ "required": true, "display": "toggle" }),
            _ => {}
        }
    }
    templates::save(&templates::parse(&file.to_string()).unwrap()).await?;

    let options = ProductOption::for_product(&product).await?;
    let summary: Vec<OptionSummary<'_>> = options
        .iter()
        .map(|option| {
            (
                option.env_key.as_str(),
                option.is_offered,
                option
                    .values
                    .iter()
                    .map(|value| {
                        (
                            value.value.as_str(),
                            value.is_offered,
                            value.price_per_month.units(),
                            value.is_default,
                        )
                    })
                    .collect(),
            )
        })
        .collect();

    assert_eq!(
        summary,
        [
            (
                "TYPE",
                true,
                vec![
                    ("PAPER", true, 0, true),
                    ("PURPUR", true, 250, false),
                    ("SPIGOT", true, 0, false),
                    ("VANILLA", false, 0, false),
                    ("FABRIC", true, 0, false),
                    ("QUILT", true, 0, false),
                ]
            ),
            (
                "DIFFICULTY",
                false,
                vec![
                    ("peaceful", true, 0, false),
                    ("easy", true, 0, false),
                    ("normal", true, 0, true),
                    ("hard", true, 0, false),
                ]
            ),
            (
                "ONLINE_MODE",
                true,
                vec![("TRUE", true, 0, true), ("FALSE", true, 0, false)]
            ),
        ]
    );

    Ok(())
}

#[laravel::test]
async fn demo_product_options_only_offer_their_templates_choices(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::catalog).await;

    for product in Product::query().with(Product::options).get().await? {
        let template = GameTemplate::find_or_fail(product.game_template_id).await?;

        for option in product.options.iter() {
            let variable = template
                .variables
                .iter()
                .find(|variable| variable.key == option.env_key)
                .unwrap_or_else(|| panic!("{} sets an unknown variable {}", product.slug, option.env_key));

            for value in option.values().get().await? {
                assert!(
                    variable.choices.iter().any(|choice| choice.value == value.value),
                    "{}: {} isn't one of {}'s choices",
                    product.slug,
                    value.value,
                    option.env_key
                );
            }
        }
    }

    Ok(())
}
