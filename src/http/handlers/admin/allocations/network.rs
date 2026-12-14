use laravel::prelude::*;

use crate::models::{AdminPolicy, Setting};
use crate::settings::Network;

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct NetworkForm {
    #[validate(required)]
    pub bind_ip: std::net::IpAddr,
    #[validate(required, max_length(255))]
    pub public_host: String,
}

/// Sets the address new ports bind to and the host customers connect to. Existing ports keep
/// their address.
pub async fn update(Valid(input): Valid<NetworkForm>) -> laravel::Result<Redirect> {
    let mut network = Setting::get::<Network>().await?;
    network.bind_ip = input.bind_ip.to_string();
    network.public_host = input.public_host;
    Setting::put(&network).await?;

    laravel::inertia::flash("success", "Network settings saved.")?;

    Ok(Redirect::back())
}
