use std::sync::Arc;

use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::prelude::*;
use laravel::{Application, inertia, model};

use crate::billing::ledger::InsufficientCredits;
use crate::billing::pricing::PricingError;
use crate::config::demo::Demo;
use crate::config::mail::Smtp;
use crate::http::middleware::HandleInertiaRequests;
use crate::models::User;
use crate::routes;
use crate::runtime::{self, Docker, Engine, Simulator};
use crate::store::SelectionError;
use crate::support::smtp::SmtpTransport;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_config(|config, _| {
            config.mail.add_mailer("smtp", MailerConfig::custom("smtp"));

            // A public demo never sends mail, whatever the mailer is set to...
            if config.section::<Demo>().enabled {
                config.mail.default = "log".into();
            }
        })
        .with_services(|app| {
            app.mail().extend("smtp", async |app, _| {
                SmtpTransport::new(app.config().section::<Smtp>())
            });
            app.singleton_as(async |app| {
                let docker: Arc<dyn Docker> = if app.config().section::<Demo>().enabled {
                    Arc::new(Simulator)
                } else {
                    Arc::new(Engine::default())
                };

                Ok(docker)
            });
        })
        .with_errors(|errors, _| {
            errors
                .status::<InsufficientCredits>(402)
                .status::<PricingError>(422)
                .status::<SelectionError>(422);
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_ticks(|ticks, _| {
            // Watched servers are sampled every second by their live task instead (`runtime::live`)...
            ticks
                .every(10.seconds(), runtime::stats::sample)
                .name("sample-server-stats")
                .when(|host| host.is_server());
        })
        .with_middleware(|middleware, config| {
            // The demo host's proxy terminates TLS; trusting it keeps URLs on https.
            if config.section::<Demo>().enabled {
                middleware.trust_proxies(["*"]);
            }

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
