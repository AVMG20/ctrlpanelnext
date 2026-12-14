//! The server page's WebSocket: `GET /servers/{uuid}/live`, upgraded on the app's own port and
//! authenticated by the session like every page. It sends the console, state, and stats of
//! `runtime::live` and takes console commands and power actions; see `respond`.

use std::sync::Arc;

use axum::extract::ws::{Utf8Bytes, WebSocketUpgrade, rejection::WebSocketUpgradeRejection};
use axum::response::{IntoResponse, Response};
use laravel::context::Context;
use laravel::http::header::{HOST, HeaderMap, ORIGIN};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit, TooManyAttempts};
use serde::Deserialize;
use serde_json::Value;

use crate::models::{Server, ServerPolicy, User};
use crate::realtime::{self, Resume, Topic};
use crate::runtime::stats::Samples;
use crate::runtime::{self, PowerAction, RuntimeError, live};

/// Browsers only send commands and power actions, so frames stay small.
const MAX_MESSAGE: usize = 16 * 1024;

/// Where a reconnecting page left off: the topic's `epoch` and the last `seq` it received.
#[laravel::query]
pub struct LiveQuery {
    pub epoch: Option<String>,
    pub after: Option<u64>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    server: Server,
    headers: HeaderMap,
    Query(query): Query<LiveQuery>,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> laravel::Result<Response> {
    user.authorize(ServerPolicy::view, &server).await?;
    laravel::abort_unless(is_same_origin(&headers), 403)?;

    let upgrade = match upgrade {
        Ok(upgrade) => upgrade,
        Err(rejection) => return Ok(rejection.into_response()),
    };

    let resume = query
        .epoch
        .zip(query.after)
        .map(|(epoch, after)| Resume { epoch, after });
    let viewer = live::watch(&server).await?;
    let history = laravel::resolve::<Samples>().await?.history(&server).await?;
    let extra = vec![realtime::frame("history", None, history)];
    let context = Context::current().expect("handling a request");

    Ok(upgrade.max_message_size(MAX_MESSAGE).on_upgrade(move |socket| {
        let topic = Arc::clone(viewer.topic());

        context.scope(realtime::relay(socket, viewer, resume, extra, move |message| {
            respond(user.clone(), server.clone(), Arc::clone(&topic), message)
        }))
    }))
}

/// A message from the server page.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Request {
    Command { command: String },
    Power { action: PowerAction },
}

/// Handles one message from a viewer, answering with an `error` frame when it fails. Commands and
/// power actions need the same permission and limits as their HTTP routes.
pub async fn respond(user: User, server: Server, topic: Arc<Topic>, message: Value) -> Option<Utf8Bytes> {
    let error = handle(&user, &server, &topic, message).await.err()?;
    let message = if let Some(refused) = error.downcast_ref::<Refused>() {
        refused.0.to_owned()
    } else if let Some(error) = error.downcast_ref::<RuntimeError>() {
        error.to_string()
    } else if error.is::<TooManyAttempts>() {
        "Slow down a little.".to_owned()
    } else {
        laravel::report(error);
        "Something went wrong. Try again.".to_owned()
    };

    Some(realtime::error(message))
}

async fn handle(user: &User, server: &Server, topic: &Topic, message: Value) -> laravel::Result<()> {
    let request = serde_json::from_value::<Request>(message).map_err(|_| Refused("That message isn't understood."))?;
    let server = server.fresh().await?.ok_or(Refused("This server is gone."))?;
    user.authorize(ServerPolicy::update, &server).await?;

    match request {
        Request::Command { command } => {
            if command.chars().count() > 1000 {
                return Err(Refused("Commands may be at most 1000 characters.").into());
            }
            rate_limit::attempt(&format!("console-commands:{}", user.id), Limit::per_minute(30)).await??;
            runtime::send_command(&server, &command).await?;
            topic.append("line", format!("\u{1b}[2m> {command}\u{1b}[0m"));
        }
        Request::Power { action } => {
            rate_limit::attempt(&format!("server-power:{}", user.id), Limit::per_minute(10)).await??;
            runtime::power(&server, action).await?;
            topic.poke();
        }
    }

    Ok(())
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct Refused(&'static str);

/// Browsers send their page's origin with every WebSocket handshake, and the session cookie goes
/// along even from other sites, so only this site's own pages may connect.
fn is_same_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(ORIGIN).and_then(|origin| origin.to_str().ok()) else {
        return true;
    };
    let host = headers.get(HOST).and_then(|host| host.to_str().ok());
    let origin_host = origin.split_once("://").map(|(_, rest)| rest);

    origin_host.is_some_and(|origin_host| Some(origin_host) == host)
}
