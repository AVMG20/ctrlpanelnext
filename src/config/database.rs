use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database {
        default: env.get("DB_CONNECTION").unwrap_or_else(|| "sqlite".into()),
        ..Database::default()
    };

    database
        .add_connection(
            "sqlite",
            ConnectionConfig::new("sqlite://storage/app/database.sqlite?mode=rwc&journal_mode=wal&busy_timeout=5000"),
        )
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://postgres@127.0.0.1/ctrlpanel"),
        )
        .apply_env(env);

    database
}
