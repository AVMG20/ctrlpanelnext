use std::collections::BTreeMap;

use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use crate::billing::{BILLABLE, Credits};
use crate::models::{Category, Product, Server, ServerStatus, TransactionKind, User};

/// How many days the overview's charts and period totals cover.
const DAYS: i64 = 30;

/// Spending on servers, net of the unused time refunded when servers are cancelled or suspended.
const REVENUE: [TransactionKind; 4] = [
    TransactionKind::Purchase,
    TransactionKind::SetupFee,
    TransactionKind::ServerCharge,
    TransactionKind::Refund,
];

pub async fn show() -> laravel::Result<Page> {
    let period = Period::ending(laravel::time::today());
    let movements = movements_since(period.previous_start).await?;
    let signups = User::query()
        .filter(User::created_at.ge(period.start_timestamp()))
        .pluck(User::created_at)
        .await?;

    let revenue = period.daily(movements.iter().filter_map(Movement::revenue));
    let signups_per_day = period.daily(signups.iter().map(|at| (*at, 1_i64)));

    Ok(inertia::render(
        "Admin/Overview",
        props! {
            stats => Stats {
                revenue: Total::compare(&period, movements.iter().filter_map(Movement::revenue)),
                deposits: Total::compare(&period, movements.iter().filter_map(Movement::deposit)),
                servers: ServerTotals::load().await?,
                users: UserTotals {
                    total: User::query().count().await?,
                    new: signups.len() as u64,
                },
            },
            revenue => revenue
                .into_iter()
                .map(|(date, units)| RevenueDay::new(date, Credits::from_units(units)))
                .collect::<Vec<_>>(),
            signups => signups_per_day
                .into_iter()
                .map(|(date, count)| SignupDay { date: date.to_string(), count })
                .collect::<Vec<_>>(),
            servers_by_status => servers_by_status().await?,
            top_products => top_products().await?,
        },
    ))
}

/// The last `DAYS` days up to and including today, and the same number of days before them.
struct Period {
    start: Date,
    previous_start: Date,
    days: Vec<Date>,
}

impl Period {
    fn ending(today: Date) -> Self {
        let start = today.saturating_sub((DAYS - 1).days());

        Self {
            start,
            previous_start: start.saturating_sub(DAYS.days()),
            days: (0..DAYS).map(|day| start.saturating_add(day.days())).collect(),
        }
    }

    fn start_timestamp(&self) -> Timestamp {
        midnight(self.start)
    }

    /// Sums the amounts into one bucket per day of the period, skipping anything before it.
    fn daily(&self, amounts: impl Iterator<Item = (Timestamp, i64)>) -> BTreeMap<Date, i64> {
        let mut buckets: BTreeMap<Date, i64> = self.days.iter().map(|day| (*day, 0)).collect();

        for (at, amount) in amounts {
            if let Some(bucket) = buckets.get_mut(&day_of(at)) {
                *bucket += amount;
            }
        }

        buckets
    }
}

#[derive(db::FromRow)]
struct Movement {
    kind: TransactionKind,
    amount: Credits,
    created_at: Timestamp,
}

impl Movement {
    fn revenue(&self) -> Option<(Timestamp, i64)> {
        REVENUE
            .contains(&self.kind)
            .then(|| (self.created_at, -self.amount.units()))
    }

    fn deposit(&self) -> Option<(Timestamp, i64)> {
        (self.kind == TransactionKind::Deposit).then(|| (self.created_at, self.amount.units()))
    }
}

async fn movements_since(start: Date) -> laravel::Result<Vec<Movement>> {
    let kinds = REVENUE.into_iter().chain([TransactionKind::Deposit]);

    db::table("credit_transactions")
        .select(["kind", "amount", "created_at"])
        .filter(col("created_at").ge(midnight(start)) & col("kind").is_in(kinds))
        .get()
        .await
}

#[derive(Serialize)]
struct Stats {
    revenue: Total,
    deposits: Total,
    servers: ServerTotals,
    users: UserTotals,
}

/// A credit total for the period, against the period before it.
#[derive(Serialize)]
struct Total {
    amount: Credits,
    amount_formatted: String,
    previous_formatted: String,
    /// The change against the previous period in whole percent, or `None` when it had nothing.
    change_percent: Option<i64>,
}

impl Total {
    fn compare(period: &Period, amounts: impl Iterator<Item = (Timestamp, i64)>) -> Self {
        let (mut current, mut previous) = (0_i64, 0_i64);

        for (at, amount) in amounts {
            if day_of(at) >= period.start {
                current += amount;
            } else {
                previous += amount;
            }
        }

        Self {
            amount: Credits::from_units(current),
            amount_formatted: Credits::from_units(current).formatted(),
            previous_formatted: Credits::from_units(previous).formatted(),
            change_percent: (previous > 0).then(|| (current - previous) * 100 / previous),
        }
    }
}

#[derive(Serialize)]
struct ServerTotals {
    /// Servers that hold resources and are billed every hour.
    active: u64,
    total: u64,
    /// What the active servers bring in per month together.
    monthly_formatted: String,
}

impl ServerTotals {
    async fn load() -> laravel::Result<Self> {
        let active = Server::query().filter(Server::status.is_in(BILLABLE));
        let monthly: Option<i64> = active.clone().sum(Server::price_per_month).await?;

        Ok(Self {
            active: active.count().await?,
            total: Server::query().count().await?,
            monthly_formatted: Credits::from_units(monthly.unwrap_or(0)).formatted(),
        })
    }
}

#[derive(Serialize)]
struct UserTotals {
    total: u64,
    /// Accounts created during the period.
    new: u64,
}

#[derive(Serialize)]
struct RevenueDay {
    date: String,
    amount: Credits,
    amount_formatted: String,
}

impl RevenueDay {
    fn new(date: Date, amount: Credits) -> Self {
        Self {
            date: date.to_string(),
            amount,
            amount_formatted: amount.formatted(),
        }
    }
}

#[derive(Serialize)]
struct SignupDay {
    date: String,
    count: i64,
}

#[derive(Serialize, db::FromRow)]
struct StatusCount {
    status: ServerStatus,
    count: i64,
}

async fn servers_by_status() -> laravel::Result<Vec<StatusCount>> {
    let mut counts: Vec<StatusCount> = db::table("servers")
        .select(("status", col("*").count().alias("count")))
        .group_by(["status"])
        .get()
        .await?;
    counts.sort_by_key(|count| std::cmp::Reverse(count.count));

    Ok(counts)
}

#[derive(db::FromRow)]
struct ProductUsage {
    product_id: u64,
    servers: i64,
    monthly: i64,
}

#[derive(Serialize)]
struct TopProduct {
    name: String,
    category: String,
    servers: i64,
    monthly_formatted: String,
}

/// The products with the most active servers, and what those servers bring in per month.
async fn top_products() -> laravel::Result<Vec<TopProduct>> {
    let mut usage: Vec<ProductUsage> = db::table("servers")
        .select((
            "product_id",
            col("*").count().alias("servers"),
            db::raw!("CAST(SUM(price_per_month) AS BIGINT)").alias("monthly"),
        ))
        .filter(col("status").is_in(BILLABLE) & col("product_id").is_not_null())
        .group_by(["product_id"])
        .get()
        .await?;
    usage.sort_by_key(|usage| (std::cmp::Reverse(usage.servers), std::cmp::Reverse(usage.monthly)));
    usage.truncate(5);

    let products = Product::find_many(usage.iter().map(|usage| usage.product_id)).await?;
    let categories = Category::find_many(products.iter().map(|product| product.category_id)).await?;

    Ok(usage
        .iter()
        .filter_map(|usage| {
            let product = products.iter().find(|product| product.id == usage.product_id)?;
            let category = categories.iter().find(|category| category.id == product.category_id);

            Some(TopProduct {
                name: product.name.clone(),
                category: category.map(|category| category.name.clone()).unwrap_or_default(),
                servers: usage.servers,
                monthly_formatted: Credits::from_units(usage.monthly).formatted(),
            })
        })
        .collect())
}

fn midnight(date: Date) -> Timestamp {
    date.to_zoned_datetime(TimeZone::UTC)
        .map(|zoned| zoned.timestamp())
        .unwrap_or_default()
}

fn day_of(at: Timestamp) -> Date {
    at.to_zoned_datetime(TimeZone::UTC).date()
}
