use laravel::prelude::*;

use crate::models::{Server, ServerPolicy, User};
use crate::runtime;

#[laravel::input]
#[validate(authenticated)]
pub struct ConsoleCommand {
    #[validate(required, max_length(1000))]
    pub command: String,
}

pub async fn store(
    user: Authenticated<User>,
    server: Server,
    Valid(input): Valid<ConsoleCommand>,
) -> laravel::Result<StatusCode> {
    user.authorize(ServerPolicy::update, &server).await?;

    runtime::send_command(&server, &input.command).await?;

    Ok(StatusCode::NO_CONTENT)
}
