use laravel::db::seeder;
use laravel::model::{FoundOrCreated, create};

use crate::billing::Credits;
use crate::billing::ledger::{self, Entry};
use crate::models::{TransactionKind, User};

struct DemoUser {
    name: &'static str,
    email: &'static str,
    is_admin: bool,
    credits: i64,
}

/// Both log in with the password `password`.
const USERS: &[DemoUser] = &[
    DemoUser {
        name: "Admin",
        email: "admin@example.com",
        is_admin: true,
        credits: 1_000,
    },
    DemoUser {
        name: "Demo Customer",
        email: "demo@example.com",
        is_admin: false,
        credits: 50,
    },
];

#[seeder]
pub async fn users() -> laravel::Result<()> {
    for demo in USERS {
        let user = User::first_or_create(
            User::email.eq(demo.email),
            create!(User::factory() { name: demo.name, email: demo.email, is_admin: demo.is_admin }),
        )
        .found_or_created()
        .await?;

        if let FoundOrCreated::Created(user) = &user {
            ledger::record(
                user,
                Entry::new(
                    TransactionKind::AdminAdjustment,
                    Credits::from_credits(demo.credits),
                    "Demo credits",
                ),
            )
            .await?;
        }
    }

    Ok(())
}
