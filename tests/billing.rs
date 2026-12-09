use app::billing::ledger::{self, Entry};
use app::billing::pricing::{HOURS_PER_MONTH, prorated_cost};
use app::billing::{self, Credits};
use app::events::{ServerCancelled, ServerSuspended, ServerTerminated, ServerUnsuspended};
use app::models::{CreditTransaction, Server, ServerStatus, Setting, SuspensionReason, TransactionKind, User};
use app::notifications::{LowBalanceWarning, ServerSuspendedNotice, ServerTerminatedNotice, TerminationWarning};
use app::settings::Billing;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{event, notification};

const HOUR: i64 = 60 * 60;

async fn customer(credits: i64) -> laravel::Result<User> {
    let user = User::factory().create().await?;

    if credits > 0 {
        ledger::record(
            &user,
            Entry::new(TransactionKind::Deposit, Credits::from_credits(credits), "Top up"),
        )
        .await?;
    }

    User::find_or_fail(user.id).await
}

async fn billed_server(user: &User, monthly: Credits) -> laravel::Result<Server> {
    let mut server = create!(Server::factory().active() { user, price_per_month: monthly }).await?;

    billing::start(&mut server).await?;

    Ok(server)
}

async fn charged(server: &Server) -> laravel::Result<Credits> {
    let charges = CreditTransaction::query()
        .filter(CreditTransaction::server_id.eq(server.id) & CreditTransaction::kind.eq(TransactionKind::ServerCharge))
        .get()
        .await?;

    Ok(-charges.iter().map(|charge| charge.amount).sum::<Credits>())
}

async fn balance(user: &User) -> laravel::Result<Credits> {
    Ok(User::find_or_fail(user.id).await?.balance)
}

fn seconds_from(from: Timestamp, to: Timestamp) -> i64 {
    to.as_second() - from.as_second()
}

#[laravel::test]
async fn starting_billing_charges_the_first_hour_in_advance(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = customer(10).await?;

    let server = billed_server(&user, Credits::from_credits(4)).await?;

    let started = server.billing_started_at.expect("billing started");
    assert_eq!(seconds_from(started, server.billed_until.expect("paid")), HOUR);
    assert_eq!(charged(&server).await?, Credits::from_units(5));
    assert_eq!(balance(&user).await?, Credits::from_units(9_995));
    assert!(ledger::is_balanced(&user).await?);

    Ok(())
}

#[laravel::test]
async fn starting_billing_fails_without_writing_when_the_first_hour_is_unaffordable(
    _app: Application,
) -> laravel::Result<()> {
    let user = customer(0).await?;
    let mut server = create!(Server::factory().active() { user: &user }).await?;

    let error = billing::start(&mut server).await.unwrap_err();

    assert!(error.is::<ledger::InsufficientCredits>());
    let server = Server::find_or_fail(server.id).await?;
    assert_eq!(server.billed_until, None);
    assert_eq!(server.billing_started_at, None);

    Ok(())
}

#[laravel::test]
async fn a_month_of_hourly_charges_costs_exactly_the_monthly_price(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = customer(10).await?;
    let monthly = Credits::from_units(4_999);
    let server = billed_server(&user, monthly).await?;

    for _ in 1..HOURS_PER_MONTH {
        app.travel(1.hour());
        billing::run().await?;
    }

    assert_eq!(charged(&server).await?, monthly);
    assert_eq!(
        user.credit_transactions().count().await?,
        u64::try_from(HOURS_PER_MONTH).unwrap() + 1
    );
    assert!(ledger::is_balanced(&user).await?);

    Ok(())
}

#[laravel::test]
async fn settling_catches_up_after_downtime_but_never_charges_more_than_an_hour_ahead(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();
    let user = customer(10).await?;
    let monthly = Credits::from_credits(73);
    let mut server = billed_server(&user, monthly).await?;
    let started = server.billing_started_at.expect("billing started");

    app.travel(5.hours().minutes(30));
    let settled = billing::settle(&mut server).await?;

    assert_eq!(settled.hours, 5);
    assert_eq!(seconds_from(started, server.billed_until.expect("paid")), 6 * HOUR);
    assert_eq!(charged(&server).await?, prorated_cost(monthly, 6 * HOUR));

    Ok(())
}

#[laravel::test]
async fn settling_twice_or_from_a_stale_copy_never_double_charges(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = customer(10).await?;
    let server = billed_server(&user, Credits::from_credits(73)).await?;
    let mut first = Server::find_or_fail(server.id).await?;
    let mut stale = Server::find_or_fail(server.id).await?;

    app.travel(3.hours());
    assert_eq!(billing::settle(&mut first).await?.hours, 3);
    assert_eq!(billing::settle(&mut stale).await?.hours, 0);
    assert_eq!(billing::settle(&mut first).await?.hours, 0);
    assert_eq!(billing::run().await?.hours_charged, 0);

    assert_eq!(charged(&server).await?, Credits::from_units(400));
    assert!(ledger::is_balanced(&user).await?);

    Ok(())
}

#[laravel::test]
async fn running_out_of_credits_suspends_the_server(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = customer(1).await?;
    let server = billed_server(&user, Credits::from_credits(730)).await?;
    let events = event::fake();
    let notifications = notification::fake();

    app.travel(1.hour());
    let summary = billing::run().await?;

    let server = Server::find_or_fail(server.id).await?;
    assert_eq!(summary.suspended, 1);
    assert_eq!(server.status, ServerStatus::Suspended);
    assert_eq!(server.suspension_reason, Some(SuspensionReason::InsufficientCredits));
    assert!(server.suspended_at.is_some());
    assert_eq!(balance(&user).await?, Credits::ZERO);
    events.assert_dispatched_where::<ServerSuspended>(|event| {
        event.server_id == server.id && event.reason == SuspensionReason::InsufficientCredits
    });
    notifications.assert_sent_to::<ServerSuspendedNotice>(&user);

    app.travel(1.hour());
    assert_eq!(billing::run().await?, billing::Summary::default());
    assert_eq!(charged(&server).await?, Credits::from_credits(1));

    Ok(())
}

#[laravel::test]
async fn suspended_servers_are_warned_then_terminated_after_the_grace_period(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    Setting::put(&Billing {
        grace_period_days: 3,
        ..Billing::default()
    })
    .await?;
    let server = Server::factory().suspended().create().await?;
    let user = User::find_or_fail(server.user_id).await?;
    let events = event::fake();
    let notifications = notification::fake();

    app.travel(47.hours());
    assert_eq!(billing::run().await?.termination_warnings, 0);

    app.travel(2.hours());
    assert_eq!(billing::run().await?.termination_warnings, 1);
    assert_eq!(billing::run().await?.termination_warnings, 0);
    notifications.assert_sent_times::<TerminationWarning>(1);

    app.travel(23.hours());
    assert_eq!(billing::run().await?.terminated, 1);

    assert_eq!(Server::find_or_fail(server.id).await?.status, ServerStatus::Terminated);
    events.assert_dispatched_where::<ServerTerminated>(|event| event.server_id == server.id);
    notifications.assert_sent_to::<ServerTerminatedNotice>(&user);

    Ok(())
}

#[laravel::test]
async fn adding_credits_resumes_servers_suspended_for_unpaid_credits(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = customer(1).await?;
    let monthly = Credits::from_credits(730);
    let server = billed_server(&user, monthly).await?;
    app.travel(1.hour());
    billing::run().await?;
    let events = event::fake();

    app.travel(10.hours());
    billing::add_credits(
        &user,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(5), "Top up"),
    )
    .await?;

    let server = Server::find_or_fail(server.id).await?;
    let restarted = server.billing_started_at.expect("billing restarted");
    assert_eq!(server.status, ServerStatus::Active);
    assert_eq!(server.suspension_reason, None);
    assert_eq!(restarted, laravel::now().timestamp());
    assert_eq!(seconds_from(restarted, server.billed_until.expect("paid")), HOUR);
    assert_eq!(charged(&server).await?, Credits::from_credits(2));
    assert_eq!(balance(&user).await?, Credits::from_credits(4));
    events.assert_dispatched_where::<ServerUnsuspended>(|event| event.server_id == server.id);
    assert!(ledger::is_balanced(&user).await?);

    Ok(())
}

#[laravel::test]
async fn admin_suspensions_are_not_lifted_by_top_ups(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = customer(10).await?;
    let mut server = billed_server(&user, Credits::from_credits(73)).await?;

    assert!(billing::suspend(&mut server, SuspensionReason::Admin).await?);
    billing::add_credits(
        &user,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(5), "Top up"),
    )
    .await?;
    billing::run().await?;

    let server = Server::find_or_fail(server.id).await?;
    assert_eq!(server.status, ServerStatus::Suspended);
    assert_eq!(server.suspension_reason, Some(SuspensionReason::Admin));

    Ok(())
}

#[laravel::test]
async fn an_admin_may_take_over_a_suspension_for_unpaid_credits(_app: Application) -> laravel::Result<()> {
    let mut server = Server::factory().suspended().create().await?;
    let user = User::find_or_fail(server.user_id).await?;

    billing::suspend(&mut server, SuspensionReason::Admin).await?;
    billing::add_credits(
        &user,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(50), "Top up"),
    )
    .await?;

    assert_eq!(Server::find_or_fail(server.id).await?.status, ServerStatus::Suspended);

    Ok(())
}

#[laravel::test]
async fn cancelling_refunds_exactly_the_unused_prepaid_time(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = customer(10).await?;
    let monthly = Credits::from_units(4_999);
    let mut server = billed_server(&user, monthly).await?;
    app.travel(3.hours());
    billing::settle(&mut server).await?;
    let events = event::fake();

    app.travel(20.minutes());
    let at = laravel::now().timestamp();
    let preview = billing::preview_cancellation(&server, at);
    let refund = billing::cancel(&mut server, at).await?;

    let started = server.billing_started_at.expect("billing started");
    let used = prorated_cost(monthly, seconds_from(started, at));
    assert_eq!(refund, Some(preview.refund));
    assert_eq!(preview.refund, prorated_cost(monthly, 4 * HOUR) - used);
    assert_eq!(charged(&server).await? - preview.refund, used);
    assert_eq!(server.status, ServerStatus::Cancelled);
    assert_eq!(server.billed_until, Some(at));
    assert!(ledger::is_balanced(&user).await?);
    events.assert_dispatched_where::<ServerCancelled>(|event| event.refund == preview.refund);

    app.travel(2.hours());
    assert_eq!(billing::cancel(&mut server, laravel::now().timestamp()).await?, None);
    assert_eq!(billing::run().await?.hours_charged, 0);

    Ok(())
}

#[laravel::test]
async fn low_balance_warnings_are_sent_once_per_window(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = customer(2).await?;
    billed_server(&user, Credits::from_credits(73)).await?;
    let notifications = notification::fake();

    assert_eq!(billing::run().await?.low_balance_warnings, 1);
    assert_eq!(billing::run().await?.low_balance_warnings, 0);
    notifications.assert_sent_to_where::<LowBalanceWarning>(&user, |sent| sent.notification().hours_left == 19);

    app.travel(25.hours());
    billing::add_credits(
        &user,
        Entry::new(TransactionKind::Deposit, Credits::from_credits(1), "Top up"),
    )
    .await?;
    assert_eq!(billing::run().await?.low_balance_warnings, 1);

    Ok(())
}

#[laravel::test]
async fn customers_with_plenty_of_credits_are_not_warned(_app: Application) -> laravel::Result<()> {
    let user = customer(100).await?;
    billed_server(&user, Credits::from_credits(73)).await?;
    let notifications = notification::fake();

    billing::run().await?;

    notifications.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn affording_a_server_needs_its_setup_fee_first_hour_and_minimum_balance(
    _app: Application,
) -> laravel::Result<()> {
    let product = create!(app::models::Product::factory() {
        price_per_month: Credits::from_credits(73),
        setup_fee: Credits::from_credits(1),
    })
    .await?;
    let quote = app::billing::pricing::quote(&product, &[], &[]).expect("quote");
    let settings = Billing {
        minimum_balance_hours: 9,
        ..Billing::default()
    };

    assert_eq!(billing::required_balance(&quote, &settings), Credits::from_units(2_000));
    Setting::put(&settings).await?;
    assert!(billing::can_afford(&customer(2).await?, &quote).await?);
    assert!(!billing::can_afford(&customer(1).await?, &quote).await?);

    Ok(())
}

#[laravel::test]
async fn the_billing_command_settles_due_servers(app: Application) -> laravel::Result<()> {
    let user = customer(10).await?;
    let server = billed_server(&user, Credits::from_credits(73)).await?;
    app.travel(2.hours());

    app.command("billing:run")
        .await
        .assert_successful()
        .assert_output_contains("Hours charged");

    assert_eq!(charged(&server).await?, Credits::from_units(300));

    Ok(())
}
