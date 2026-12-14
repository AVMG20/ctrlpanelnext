use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("game_templates", |table| {
            table.string("source").nullable();
        })
        .await
}
