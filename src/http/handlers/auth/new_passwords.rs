use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::config::demo::Demo;
use crate::http::handlers::auth::sessions;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct NewPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::auth::page(reset_password)]
pub async fn create(Params(token): Params<String>, Query(ResetLink { email }): Query<ResetLink>) -> Page {
    inertia::render("Auth/ResetPassword", props! { token, email })
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<NewPassword>) -> laravel::Result<Redirect> {
    if Demo::protects(&form.email) {
        inertia::flash(
            "warning",
            "The demo accounts keep their password, so the demo works for everyone.",
        )?;
        return Ok(redirect!(sessions::create));
    }

    passwords.reset(&form.email, &form.token, &form.password).await?;

    Ok(redirect!(sessions::create).with("status", "Your password has been reset."))
}
