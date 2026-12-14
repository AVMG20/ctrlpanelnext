//! The settings tab: rename the server, reinstall it (`reinstalls`), or cancel it through the
//! billing page's cancellation, with the refund it would get.

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::billing;
use crate::http::handlers::servers::ServerSummary;
use crate::models::{Server, ServerPolicy, ServerStatus, User};

/// What cancelling now would refund, as the danger zone shows it.
#[derive(Serialize)]
struct Cancellation {
    refund_formatted: String,
    paid_until: Option<laravel::time::Timestamp>,
    previewed_at: laravel::time::Timestamp,
}

pub async fn show(user: Authenticated<User>, server: Server) -> laravel::Result<Page> {
    user.authorize(ServerPolicy::view, &server).await?;

    let now = laravel::now().timestamp();
    let ended = matches!(
        server.status,
        ServerStatus::Cancelled | ServerStatus::Terminated | ServerStatus::Deleting
    );
    let cancellation = (!ended).then(|| {
        let preview = billing::preview_cancellation(&server, now);
        Cancellation {
            refund_formatted: preview.refund_formatted,
            paid_until: preview.paid_until,
            previewed_at: now,
        }
    });
    let server = ServerSummary::load(server).await?;

    Ok(inertia::render("Server/Settings", props! { server, cancellation }))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ServerSettings {
    #[validate(required, max_length(64))]
    pub name: String,
}

pub async fn update(
    user: Authenticated<User>,
    mut server: Server,
    Valid(input): Valid<ServerSettings>,
) -> laravel::Result<Redirect> {
    user.authorize(ServerPolicy::update, &server).await?;

    update!(server { name: input.name }).await?;
    inertia::flash("success", "Server renamed.")?;

    Ok(Redirect::back())
}
