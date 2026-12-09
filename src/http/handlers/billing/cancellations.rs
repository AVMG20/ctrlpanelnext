//! Cancelling a server from the billing page, refunding its unused prepaid time.

use laravel::inertia;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::billing;
use crate::models::{Server, ServerPolicy, User};

/// How long the refund a customer was shown stays valid, so they get exactly that amount...
const PREVIEW_VALID_MINUTES: i64 = 10;

#[laravel::input]
#[validate(authenticated)]
pub struct NewCancellation {
    /// When the refund the customer confirmed was previewed.
    pub previewed_at: Option<Timestamp>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut server: Server,
    Valid(input): Valid<NewCancellation>,
) -> laravel::Result<Redirect> {
    user.authorize(ServerPolicy::delete, &server).await?;

    let now = laravel::now().timestamp();
    let at = input
        .previewed_at
        .map_or(now, |at| at.clamp(now.minus(PREVIEW_VALID_MINUTES.minutes()), now));

    match billing::cancel(&mut server, at).await? {
        Some(refund) => inertia::flash(
            "success",
            format!("{} was cancelled and {} credits were refunded.", server.name, refund),
        )?,
        None => inertia::flash("info", format!("{} had already ended.", server.name))?,
    }

    Ok(Redirect::back())
}
