use laravel::prelude::*;

use crate::models::{Server, ServerPolicy, User};
use crate::runtime::{self, PowerAction};

#[laravel::input]
#[validate(authenticated)]
pub struct PowerSignal {
    pub action: PowerAction,
}

pub async fn store(
    user: Authenticated<User>,
    server: Server,
    Valid(input): Valid<PowerSignal>,
) -> laravel::Result<StatusCode> {
    user.authorize(ServerPolicy::update, &server).await?;

    runtime::power(&server, input.action).await?;

    Ok(StatusCode::ACCEPTED)
}
