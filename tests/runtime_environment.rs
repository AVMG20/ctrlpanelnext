use std::collections::BTreeMap;

use app::models::TemplateVariable;
use app::runtime::environment::{check, is_valid_key, parse_rules, startup_arguments};

fn variable(rules: &str) -> TemplateVariable {
    TemplateVariable {
        key: "VALUE".into(),
        label: "Value".into(),
        description: None,
        default: String::new(),
        user_editable: true,
        rules: Some(rules.into()),
        ..Default::default()
    }
}

#[laravel::test]
fn rules_accept_and_reject_values() {
    assert!(check(&variable("required|in:easy,hard"), "easy").is_ok());
    assert!(check(&variable("required|in:easy,hard"), "medium").is_err());
    assert!(check(&variable("required"), "").is_err());
    assert!(check(&variable("max:5"), "").is_ok());
    assert!(check(&variable("integer|between:1,10"), "11").is_err());
    assert!(check(&variable("integer|between:1,10"), "10").is_ok());
    assert!(check(&variable("max:3"), "abcd").is_err());
    assert!(check(&variable("alpha_dash"), "my-world_1").is_ok());
    assert!(check(&variable("alpha_dash"), "my world").is_err());
    assert!(check(&variable("regex:/^[0-9,]*$/"), "123,456").is_ok());
    assert!(check(&variable("regex:/^[0-9,]*$/"), "1;rm").is_err());
}

#[laravel::test]
fn values_cannot_carry_control_characters() {
    assert!(check(&variable("max:100"), "hi\nenable-rcon=true").is_err());
    assert!(check(&variable("max:100"), "hi\rthere").is_err());
    assert!(check(&variable("max:100"), "nul\0byte").is_err());
}

#[laravel::test]
fn unknown_rules_are_rejected() {
    assert!(parse_rules("required|exists:users").is_err());
    assert!(parse_rules("max:abc").is_err());
    assert!(parse_rules("required|max:10|in:a,b").is_ok());
}

#[laravel::test]
fn keys_must_be_plain_names() {
    assert!(is_valid_key("SERVER_PORT"));
    assert!(is_valid_key("_PRIVATE"));
    assert!(!is_valid_key("1ABC"));
    assert!(!is_valid_key("A=B"));
    assert!(!is_valid_key("A B"));
    assert!(!is_valid_key(""));
}

#[laravel::test]
fn startup_commands_split_without_a_shell() {
    let environment = BTreeMap::from([
        ("JAR".to_owned(), "server.jar; rm -rf / #".to_owned()),
        ("MOTD".to_owned(), "$(reboot) `id`".to_owned()),
    ]);

    let arguments = startup_arguments(r#"java -jar {{JAR}} --motd "{{MOTD}}" 'it''s' a\ b"#, &environment).unwrap();

    assert_eq!(
        arguments,
        [
            "java",
            "-jar",
            "server.jar; rm -rf / #",
            "--motd",
            "$(reboot) `id`",
            "its",
            "a b"
        ]
    );
}

#[laravel::test]
fn startup_commands_need_defined_placeholders_and_closed_quotes() {
    assert!(startup_arguments("run {{MISSING}}", &BTreeMap::new()).is_err());
    assert!(startup_arguments("run \"open", &BTreeMap::new()).is_err());
}
