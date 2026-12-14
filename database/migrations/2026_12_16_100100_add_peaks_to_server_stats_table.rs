use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("server_stats", |table| {
            table.double("cpu_percent_max").default(0);
            table.big_integer("memory_bytes_max").default(0);
        })
        .await
}
