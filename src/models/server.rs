use std::collections::BTreeMap;

use laravel::auth::{Access, policy};
use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::billing::Credits;
use crate::billing::pricing::Configuration;
use crate::models::{Allocation, Backup, GameTemplate, Limits, Product, User};

/// The server's lifecycle as billing and provisioning see it. Whether its container is running
/// is runtime state that the Docker runtime reports, never a stored status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ServerStatus {
    #[default]
    Installing,
    InstallFailed,
    Active,
    Suspended,
    Cancelled,
    Deleting,
    /// Ended by billing after a suspension outlasted the grace period.
    Terminated,
}

/// Why a server is suspended. Only servers suspended for unpaid credits resume on their own once
/// the balance covers them again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SuspensionReason {
    InsufficientCredits,
    Admin,
}

#[model(route_key = "uuid")]
pub struct Server {
    pub id: u64,
    /// The public identifier used in URLs, so customers never see sequential IDs.
    pub uuid: Uuid,
    pub user_id: u64,
    pub product_id: Option<u64>,
    pub game_template_id: u64,
    pub name: String,
    #[default]
    pub status: ServerStatus,
    /// A snapshot of the product's limits plus addons at purchase time.
    #[embed(prefix = "")]
    pub limits: Limits,
    /// A snapshot of the price at purchase time: base, options, and addons.
    pub price_per_month: Credits,
    /// The resolved template variables the container starts with.
    #[default]
    pub environment: Json<BTreeMap<String, String>>,
    /// The options and addons the customer chose, as priced at purchase time.
    #[default]
    pub configuration: Json<Configuration>,
    pub image: String,
    pub container_id: Option<String>,
    /// Why the last install failed, shown to the owner and admins.
    pub install_error: Option<String>,
    /// Where the current billing run starts: charges are cumulative from here, so hourly
    /// settlements never drift. Resuming after a suspension starts a new run.
    pub billing_started_at: Option<Timestamp>,
    /// How far the server is prepaid.
    pub billed_until: Option<Timestamp>,
    pub suspended_at: Option<Timestamp>,
    pub suspension_reason: Option<SuspensionReason>,
    pub termination_warned_at: Option<Timestamp>,
    pub cancelled_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub product: BelongsTo<Option<Product>>,
    #[belongs_to]
    pub game_template: BelongsTo<GameTemplate>,
    #[has_many]
    pub allocations: HasMany<Allocation>,
    #[has_many]
    pub backups: HasMany<Backup>,
}

/// Customers reach only their own servers, and anyone else gets a `404` so server UUIDs can't be
/// probed. Admins reach every server.
pub struct ServerPolicy;

#[policy]
impl ServerPolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_admin.then_some(true)
    }

    pub fn view(user: &User, server: &Server) -> Access {
        Self::owner(user, server)
    }

    pub fn update(user: &User, server: &Server) -> Access {
        Self::owner(user, server)
    }

    pub fn delete(user: &User, server: &Server) -> Access {
        Self::owner(user, server)
    }
}

impl ServerPolicy {
    fn owner(user: &User, server: &Server) -> Access {
        if user.id == server.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Server)]
pub struct ServerFactory;

impl ServerFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Server> {
        create!(Server {
            uuid: laravel::str::uuid(),
            user: User::factory(),
            game_template: GameTemplate::factory(),
            name: fake.words(2),
            limits: (Limits {
                memory_mb: 2048,
                cpu_percent: 100,
                disk_mb: 10_240,
                swap_mb: 0,
                port_limit: 1,
                backup_limit: 1,
                database_limit: None,
            }),
            price_per_month: Credits::from_credits(5),
            image: "itzg/minecraft-server:latest",
        })
    }

    pub fn active(self) -> Self {
        self.state(|server, _| server.status(ServerStatus::Active))
    }

    pub fn suspended(self) -> Self {
        self.state(|server, _| {
            server
                .status(ServerStatus::Suspended)
                .suspended_at(laravel::now())
                .suspension_reason(SuspensionReason::InsufficientCredits)
        })
    }
}
