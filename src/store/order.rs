//! Placing an order: turning a configured product into a billed server that the runtime installs.

use laravel::db::{self, Json, col, values};
use laravel::errors::Status;
use laravel::model::{create, update};

use crate::billing::ledger::{self, Entry};
use crate::billing::pricing::Quote;
use crate::billing::{self, Credits};
use crate::models::{EnvironmentContext, GameTemplate, Product, Server, ServerStatus, Setting, TransactionKind, User};
use crate::runtime::{self, Docker, allocations};
use crate::settings::Billing;
use crate::store::ConfiguredProduct;

#[derive(Debug, thiserror::Error, Status)]
pub enum OrderError {
    #[error("You need {shortfall} more credits to order this server.")]
    #[status(402)]
    CannotAfford { shortfall: String },

    #[error("This product just sold out.")]
    #[status(422)]
    SoldOut,

    #[error("This game isn't available right now.")]
    #[status(422)]
    GameUnavailable,
}

/// Buys the configured product for the user: one transaction reserves its ports, creates the
/// server with a snapshot of its limits, price, environment, configuration, and image, charges
/// the setup fee and the first hour, and takes one from limited stock. Any failure rolls all of
/// it back. The install is queued once the order is committed.
pub async fn place(
    user: &User,
    configured: &ConfiguredProduct<'_>,
    quote: &Quote,
    name: &str,
) -> laravel::Result<Server> {
    let product = configured.product;
    let template = GameTemplate::find_or_fail(product.game_template_id).await?;
    if !template.is_active {
        return Err(OrderError::GameUnavailable.into());
    }

    let settings = Setting::get::<Billing>().await?;
    let required = billing::required_balance(quote, &settings);
    if !billing::can_afford(user, quote).await? {
        return Err(OrderError::CannotAfford {
            shortfall: (required - user.balance).formatted(),
        }
        .into());
    }

    laravel::resolve::<dyn Docker>().await?.ping().await?;

    let server = db::transaction(async |_| {
        let mut server = create!(Server {
            uuid: laravel::str::uuid(),
            user: user,
            product: product,
            game_template: &template,
            name: name,
            status: ServerStatus::Installing,
            limits: quote.limits,
            price_per_month: quote.monthly,
            configuration: Json(quote.configuration.clone()),
            image: &template.docker_image,
        })
        .await?;

        let ports = allocations::assign(&server, quote.limits.port_limit).await?;
        let environment = template.environment(
            &quote.configuration.environment(),
            &EnvironmentContext {
                limits: &quote.limits,
                port: ports[0].port,
                server_name: name,
            },
        );
        update!(server {
            environment: Json(environment)
        })
        .await?;

        take_stock(product).await?;

        if quote.setup_fee > Credits::ZERO {
            let entry = Entry::new(
                TransactionKind::SetupFee,
                -quote.setup_fee,
                format!("{name} · setup fee"),
            )
            .server(server.id);

            ledger::spend(user, entry).await?;
        }

        billing::start(&mut server).await?;

        Ok(server)
    })
    .await?;

    runtime::provision(&server).await?;

    Ok(server)
}

/// Takes one from a limited stock, refusing when another order took the last one.
async fn take_stock(product: &Product) -> laravel::Result<()> {
    if product.stock.is_none() {
        return Ok(());
    }

    let taken = Product::query()
        .filter(Product::id.eq(product.id) & Product::stock.gt(0))
        .update_values(values! { stock: col("stock") - 1 })
        .await?;

    if taken == 0 {
        return Err(OrderError::SoldOut.into());
    }

    Ok(())
}
