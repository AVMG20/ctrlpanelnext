//! The public demo's data (`APP_DEMO=true`): customers with weeks of credit history, servers across
//! every game bought through the checkout's own `store::order::place`, and an hour of resource
//! history on each, so every chart has something to show. Each customer is seeded once, when the
//! account is created; later runs only refill the last hour of charts and start stopped servers.

use laravel::db::seeder;
use laravel::model::{FoundOrCreated, create, row, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};

use crate::billing::ledger::{self, Entry};
use crate::billing::{self, BILLABLE, Credits, pricing};
use crate::config::demo::Demo;
use crate::models::{CreditTransaction, Product, Server, ServerStat, ServerStatus, TransactionKind, User};
use crate::runtime::{self, Docker, PowerAction, Simulator, disk, spec};
use crate::store::{Offer, Selection, order};

struct Customer {
    name: &'static str,
    email: &'static str,
    is_admin: bool,
    /// How many days ago the account was created.
    joined: i64,
    /// Deposits as days ago and whole credits.
    deposits: &'static [(i64, i64)],
    servers: &'static [Order],
}

struct Order {
    product: &'static str,
    name: &'static str,
    /// How many days of earlier use the history charges for.
    used_days: i64,
    /// How many days ago a server that's only history was cancelled; others are bought now.
    ended: Option<i64>,
}

const fn order(product: &'static str, name: &'static str, used_days: i64) -> Order {
    Order {
        product,
        name,
        used_days,
        ended: None,
    }
}

const CUSTOMERS: &[Customer] = &[
    Customer {
        name: "Admin",
        email: "admin@example.com",
        is_admin: true,
        joined: 60,
        deposits: &[(60, 100)],
        servers: &[
            order("minecraft-diamond", "Staff Creative", 24),
            order("valheim-jarl", "Admin Valheim", 10),
        ],
    },
    Customer {
        name: "Demo Customer",
        email: "demo@example.com",
        is_admin: false,
        joined: 45,
        deposits: &[(45, 15), (30, 10), (16, 10), (4, 10)],
        servers: &[
            order("minecraft-stone", "Survival SMP", 40),
            order("terraria-wizard", "Calamity Run", 15),
            order("bedrock-boulder", "Family Realm", 7),
        ],
    },
    Customer {
        name: "Mila Jansen",
        email: "mila@example.com",
        is_admin: false,
        joined: 52,
        deposits: &[(52, 25), (31, 20), (9, 20)],
        servers: &[order("palworld-lamball", "Pal Island", 30)],
    },
    Customer {
        name: "Tom Becker",
        email: "tom@example.com",
        is_admin: false,
        joined: 34,
        deposits: &[(34, 5), (13, 5)],
        servers: &[order("minecraft-dirt", "Tom's World", 33)],
    },
    Customer {
        name: "Sara Lind",
        email: "sara@example.com",
        is_admin: false,
        joined: 28,
        deposits: &[(28, 30)],
        servers: &[
            order("valheim-viking", "Viking Saga", 26),
            Order {
                product: "terraria-guide",
                name: "Old Terraria",
                used_days: 20,
                ended: Some(12),
            },
        ],
    },
    Customer {
        name: "Jonas Weber",
        email: "jonas@example.com",
        is_admin: false,
        joined: 22,
        deposits: &[(22, 40), (5, 20)],
        servers: &[order("minecraft-diamond", "Skyblock Network", 20)],
    },
    Customer {
        name: "Priya Patel",
        email: "priya@example.com",
        is_admin: false,
        joined: 17,
        deposits: &[(17, 10)],
        servers: &[],
    },
    Customer {
        name: "Lucas Moreau",
        email: "lucas@example.com",
        is_admin: false,
        joined: 11,
        deposits: &[(11, 10)],
        servers: &[order("bedrock-pebble", "Lucas & Friends", 10)],
    },
    Customer {
        name: "Emma Novak",
        email: "emma@example.com",
        is_admin: false,
        joined: 6,
        deposits: &[(6, 25)],
        servers: &[order("terraria-moon-lord", "Moon Lord Raid", 5)],
    },
    Customer {
        name: "Noah Fischer",
        email: "noah@example.com",
        is_admin: false,
        joined: 2,
        deposits: &[(2, 5)],
        servers: &[],
    },
];

/// Seeds the demo. Refuses outside demo mode, since it orders servers on the configured engine.
#[seeder(without_events)]
pub async fn demo() -> laravel::Result<()> {
    if !Demo::is_on() {
        return Err(laravel::Error::msg(
            "The demo seed only runs in demo mode (APP_DEMO=true).",
        ));
    }

    super::catalog().await?;
    super::allocations().await?;

    for customer in CUSTOMERS {
        let user = User::first_or_create(
            User::email.eq(customer.email),
            create!(User::factory() {
                name: customer.name,
                email: customer.email,
                is_admin: customer.is_admin,
                created_at: days_ago(customer.joined),
            }),
        )
        .found_or_created()
        .await?;

        if let FoundOrCreated::Created(user) = user {
            history(&user, customer).await?;
            buy_servers(&user, customer).await?;
        }
    }

    let servers = demo_servers().await?;
    backfill_stats(&servers).await?;
    start_stopped(&servers).await?;

    Ok(())
}

/// Deposits and each server's earlier use, written through the ledger in the order they
/// happened and dated back.
async fn history(user: &User, customer: &Customer) -> laravel::Result<()> {
    let mut entries: Vec<(Timestamp, Entry)> = Vec::new();

    for (days, credits) in customer.deposits {
        let at = days_ago(*days).plus(10.hours()).plus(((*days * 37) % 600).minutes());
        entries.push((
            at,
            Entry::new(
                TransactionKind::Deposit,
                Credits::from_credits(*credits),
                "Credit deposit",
            ),
        ));
    }

    for order in customer.servers {
        let monthly = quote(order.product).await?.1.monthly;
        let daily = pricing::prorated_cost(monthly, 24 * 60 * 60);

        for days in order.ended.unwrap_or(0) + 1..=order.used_days {
            let at = days_ago(days).plus(23.hours()).plus(50.minutes());
            entries.push((
                at,
                Entry::new(
                    TransactionKind::ServerCharge,
                    -daily,
                    format!("{} · 24 hours", order.name),
                ),
            ));
        }
    }

    entries.sort_by_key(|(at, _)| *at);

    for (at, entry) in entries {
        let transaction = if entry.kind == TransactionKind::Deposit {
            billing::add_credits(user, entry).await?
        } else {
            ledger::record(user, entry).await?
        };
        backdate(&transaction, at).await?;
    }

    Ok(())
}

/// Buys the customer's current servers the way checkout does.
async fn buy_servers(user: &User, customer: &Customer) -> laravel::Result<()> {
    for order in customer.servers.iter().filter(|order| order.ended.is_none()) {
        let user = User::find_or_fail(user.id).await?;
        let (offer, quote) = quote(order.product).await?;
        let configured = offer.resolve(&Selection::default())?;

        order::place(&user, &configured, &quote, order.name).await?;
    }

    Ok(())
}

async fn quote(product: &str) -> laravel::Result<(Offer, pricing::Quote)> {
    let product = Product::first_where(Product::slug.eq(product))
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("The demo catalog has no product `{product}`.")))?;
    let offer = Offer::load(product).await?;
    let quote = offer.resolve(&Selection::default())?.quote()?;

    Ok((offer, quote))
}

/// Ledger entries are dated when they're written, so the history's are moved back to when they
/// happened. Only the date changes: amounts and balances stay as the ledger wrote them.
async fn backdate(transaction: &CreditTransaction, at: Timestamp) -> laravel::Result<()> {
    update!(CreditTransaction::query().filter(CreditTransaction::id.eq(transaction.id)) {
        created_at: at,
    })
    .await?;

    Ok(())
}

async fn demo_servers() -> laravel::Result<Vec<Server>> {
    let emails = CUSTOMERS.iter().map(|customer| customer.email);
    let users = User::query().filter(User::email.is_in(emails)).pluck(User::id).await?;

    Server::query()
        .filter(Server::user_id.is_in(users) & Server::status.is_in(BILLABLE))
        .get()
        .await
}

/// Fills the minutes of the last hour that have no saved stats, so the server pages' charts start
/// full after a deploy.
async fn backfill_stats(servers: &[Server]) -> laravel::Result<()> {
    let now = Timestamp::from_second(laravel::now().timestamp().as_second().div_euclid(60) * 60)?;
    let hour_ago = now.minus(1.hour());

    for server in servers {
        let saved = ServerStat::query()
            .filter(ServerStat::server_id.eq(server.id) & ServerStat::recorded_at.ge(hour_ago))
            .pluck(ServerStat::recorded_at)
            .await?;
        let disk = disk::current_usage(server).await.unwrap_or(0) as i64;

        let rows = (1..=60)
            .map(|minutes| now.minus(minutes.minutes()))
            .filter(|minute| !saved.contains(minute))
            .map(|minute| {
                let usage = Minute::of(server, minute);

                row!(ServerStat {
                    server_id: server.id,
                    recorded_at: minute,
                    cpu_percent: usage.cpu,
                    cpu_percent_max: usage.cpu_max,
                    memory_bytes: usage.memory,
                    memory_bytes_max: usage.memory_max,
                    disk_bytes: disk,
                    network_rx_bytes: usage.rx,
                    network_tx_bytes: usage.tx,
                })
            })
            .collect::<Vec<_>>();

        if !rows.is_empty() {
            ServerStat::insert(rows).await?;
        }
    }

    Ok(())
}

/// A minute of a server's simulated use, sampled every ten seconds like the stats tick does.
struct Minute {
    cpu: f64,
    cpu_max: f64,
    memory: i64,
    memory_max: i64,
    rx: i64,
    tx: i64,
}

impl Minute {
    fn of(server: &Server, minute: Timestamp) -> Self {
        let start = minute.as_millisecond();
        let samples: Vec<_> = (0..6)
            .map(|tick| Simulator::steady_usage(server, start + tick * 10_000))
            .collect();
        let (first, next) = (samples[0], Simulator::steady_usage(server, start + 60_000));
        let count = samples.len() as f64;

        Self {
            cpu: samples.iter().map(|sample| sample.cpu_percent).sum::<f64>() / count,
            cpu_max: samples.iter().map(|sample| sample.cpu_percent).fold(0.0, f64::max),
            memory: (samples.iter().map(|sample| sample.memory_bytes as f64).sum::<f64>() / count) as i64,
            memory_max: samples.iter().map(|sample| sample.memory_bytes).max().unwrap_or(0) as i64,
            rx: (next.network_rx_bytes.saturating_sub(first.network_rx_bytes) / 60) as i64,
            tx: (next.network_tx_bytes.saturating_sub(first.network_tx_bytes) / 60) as i64,
        }
    }
}

/// Starts the installed demo servers that aren't running, such as after the cache was cleared.
async fn start_stopped(servers: &[Server]) -> laravel::Result<()> {
    let docker = laravel::resolve::<dyn Docker>().await?;

    for server in servers.iter().filter(|server| server.status == ServerStatus::Active) {
        let running = docker
            .inspect_container(&spec::container_name(server))
            .await?
            .is_some_and(|info| info.running);

        if !running {
            runtime::power(server, PowerAction::Start).await?;
        }
    }

    Ok(())
}

fn days_ago(days: i64) -> Timestamp {
    let today = laravel::time::today();

    today
        .saturating_sub(days.days())
        .to_zoned_datetime(laravel::time::tz::TimeZone::UTC)
        .map(|day| day.timestamp())
        .unwrap_or_default()
}
