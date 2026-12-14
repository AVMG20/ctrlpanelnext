use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("backups", |table| {
            table.text("error").nullable();
            table.string("restore_status").length(16).nullable();
            table.text("restore_error").nullable();
            table.boolean("restart_after_restore").default(false);
            table.timestamp("restore_started_at").nullable();
            table.timestamp("restore_finished_at").nullable();
        })
        .await
}
