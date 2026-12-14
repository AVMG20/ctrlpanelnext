use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Tests run on SQLite unless `TEST_DATABASE_URL` points them at another database (CI sets it to
/// PostgreSQL), so every migration and query is exercised on both.
const SQLITE_TEST_DATABASE: &str = "sqlite://storage/framework/testing/database.sqlite?mode=rwc";

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    let database_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| SQLITE_TEST_DATABASE.to_owned());

    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_DEMO", "false"),
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("DB_CONNECTION", "testing"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_env("DATABASE_URL", database_url)
        .refresh_database()
}
