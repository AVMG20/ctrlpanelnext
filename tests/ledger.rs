use app::billing::Credits;
use app::billing::ledger::{self, Entry, InsufficientCredits};
use app::models::{CreditTransaction, Server, TransactionKind, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn deposits_update_the_balance_and_the_ledger_together(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let transaction = ledger::record(
        &user,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(20), "Top up"),
    )
    .await?;

    assert_eq!(transaction.balance_after, Credits::from_credits(20));
    assert_eq!(User::find_or_fail(user.id).await?.balance, Credits::from_credits(20));
    assert!(ledger::is_balanced(&user).await?);

    Ok(())
}

#[laravel::test]
async fn spending_more_than_the_balance_fails_without_writing(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    ledger::record(
        &user,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(5), "Top up"),
    )
    .await?;

    let error = ledger::spend(
        &user,
        Entry::new(TransactionKind::Purchase, -Credits::from_credits(6), "Stone"),
    )
    .await
    .unwrap_err();

    assert!(error.is::<InsufficientCredits>());
    assert_eq!(User::find_or_fail(user.id).await?.balance, Credits::from_credits(5));
    assert_eq!(user.credit_transactions().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn spending_within_the_balance_succeeds(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    ledger::record(
        &user,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(10), "Top up"),
    )
    .await?;

    let transaction = ledger::spend(
        &user,
        Entry::new(TransactionKind::Purchase, -Credits::from_credits(10), "Stone"),
    )
    .await?;

    assert_eq!(transaction.balance_after, Credits::ZERO);
    assert!(ledger::is_balanced(&user).await?);

    Ok(())
}

#[laravel::test]
async fn metered_charges_may_overdraw(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let server = create!(Server::factory() { user: &user }).await?;

    let transaction = ledger::record(
        &user,
        Entry::new(TransactionKind::ServerCharge, -Credits::from_units(5), "Hourly usage")
            .server(server.id)
            .meta(json!({ "hours": 1 })),
    )
    .await?;

    assert_eq!(transaction.balance_after, Credits::from_units(-5));
    assert_eq!(transaction.server_id, Some(server.id));
    assert!(ledger::is_balanced(&user).await?);

    Ok(())
}

#[laravel::test]
async fn the_balance_always_matches_the_sum_of_the_ledger(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for units in [10_000, -2_500, -33, 1_000, -7_777] {
        ledger::record(
            &user,
            Entry::new(TransactionKind::AdminAdjustment, Credits::from_units(units), "Adjust"),
        )
        .await?;
    }

    let transactions = user.credit_transactions().order_by(CreditTransaction::id).get().await?;
    let mut running = Credits::ZERO;
    for transaction in &transactions {
        running += transaction.amount;
        assert_eq!(transaction.balance_after, running);
    }

    assert_eq!(User::find_or_fail(user.id).await?.balance, running);
    assert!(ledger::is_balanced(&user).await?);

    Ok(())
}
