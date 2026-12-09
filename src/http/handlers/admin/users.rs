use laravel::inertia::{self, Page, props};

use crate::models::User;

pub async fn index() -> laravel::Result<Page> {
    let users = User::query().order_by(User::id).get().await?;

    Ok(inertia::render("Admin/Users/Index", props! { users }))
}
