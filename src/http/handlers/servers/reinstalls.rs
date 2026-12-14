use laravel::inertia;
use laravel::prelude::*;

use crate::models::{Server, ServerPolicy, User};
use crate::runtime;

#[laravel::input]
#[validate(authenticated)]
pub struct NewReinstall {
    /// Keep the server's files, or wipe them for a fresh install. Asked explicitly (SRV-61).
    #[validate(required)]
    pub keep_data: bool,
}

pub async fn store(
    user: Authenticated<User>,
    mut server: Server,
    Valid(input): Valid<NewReinstall>,
) -> laravel::Result<Redirect> {
    user.authorize(ServerPolicy::update, &server).await?;

    runtime::reinstall(&mut server, input.keep_data).await?;
    inertia::flash(
        "success",
        if input.keep_data {
            "Reinstalling. Your files are kept."
        } else {
            "Reinstalling from scratch. Your files were wiped."
        },
    )?;

    Ok(Redirect::back())
}
