use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("servers", |table| {
            table.timestamp("billing_started_at").nullable();
            table.string("suspension_reason").length(32).nullable();
            table.timestamp("termination_warned_at").nullable();
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            table.timestamp("low_balance_warned_at").nullable();
        })
        .await
}
