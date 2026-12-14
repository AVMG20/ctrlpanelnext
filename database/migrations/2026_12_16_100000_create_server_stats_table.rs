use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("server_stats", |table| {
            table.id();
            table.foreign_id("server_id").constrained().cascade_on_delete();
            table.timestamp("recorded_at");
            table.double("cpu_percent").default(0);
            table.big_integer("memory_bytes").default(0);
            table.big_integer("disk_bytes").default(0);
            table.big_integer("network_rx_bytes").default(0);
            table.big_integer("network_tx_bytes").default(0);

            table.index(["server_id", "recorded_at"]);
            table.index(["recorded_at"]);
        })
        .await
}
