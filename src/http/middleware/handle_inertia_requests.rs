use laravel::head::{self, Head, Icon};
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use laravel::storage;
use serde::Serialize;
use serde_json::json;

use crate::billing::Credits;
use crate::config::demo::Demo;
use crate::models::{Notification, Setting, User};
use crate::settings::{Branding, ThemePreset};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let branding = SharedBranding::resolve(Setting::get::<Branding>().await?).await?;
        let user: Option<User> = request.user().await?;
        let (unread_count, recent) = match &user {
            Some(user) => (
                Notification::query()
                    .filter(Notification::user_id.eq(user.id) & Notification::is_unread())
                    .count()
                    .await?,
                Notification::query()
                    .filter(Notification::user_id.eq(user.id))
                    .order_by(Notification::created_at.desc())
                    .order_by(Notification::id.desc())
                    .limit(5)
                    .get()
                    .await?,
            ),
            None => (0, Vec::new()),
        };

        head::merge(
            Head::new()
                .title_template(format!("%s · {}", branding.store_name))
                .icon(Icon::new(&branding.favicon_url)),
        );

        Ok(props! {
            name => laravel::config().app.name.clone(),
            branding,
            auth => json!({ "user": user.map(AuthUser::from) }),
            notifications => json!({ "unread_count": unread_count, "recent": recent }),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            demo => Demo::is_on(),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}

/// The signed-in user as every page sees it: no secrets, and the balance ready to display.
#[derive(Serialize)]
struct AuthUser {
    id: u64,
    name: String,
    email: String,
    is_admin: bool,
    balance: Credits,
    balance_formatted: String,
}

impl From<User> for AuthUser {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            balance_formatted: user.balance.formatted(),
            balance: user.balance,
            name: user.name,
            email: user.email,
            is_admin: user.is_admin,
        }
    }
}

#[derive(Serialize)]
struct SharedBranding {
    store_name: String,
    logo_url: Option<String>,
    icon_url: Option<String>,
    favicon_url: String,
    theme: ThemePreset,
}

impl SharedBranding {
    async fn resolve(branding: Branding) -> laravel::Result<Self> {
        let favicon_url = match public_url(branding.favicon_path).await? {
            Some(url) => url,
            None => "/favicon.svg".to_owned(),
        };

        Ok(Self {
            store_name: branding.store_name,
            logo_url: public_url(branding.logo_path).await?,
            icon_url: public_url(branding.icon_path).await?,
            favicon_url,
            theme: branding.theme,
        })
    }
}

async fn public_url(path: Option<String>) -> laravel::Result<Option<String>> {
    match path {
        Some(path) => Ok(Some(storage::disk("public")?.url(&path).await?)),
        None => Ok(None),
    }
}
