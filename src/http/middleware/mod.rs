mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::AdminPolicy;

pub use handle_inertia_requests::HandleInertiaRequests;

/// Lets only admins through. Run it after `Authenticate`, so guests are sent to the login page.
#[middleware]
pub async fn ensure_admin(request: Request, next: Next) -> laravel::Result<Response> {
    request.authorize(AdminPolicy::access, ()).await?;

    Ok(next.run(request).await)
}
