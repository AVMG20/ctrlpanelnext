use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("allocations", |table| {
            table.id();
            table.ip_address("ip");
            table.integer("port");
            table.foreign_id("server_id").nullable().constrained().null_on_delete();
            table.boolean("is_primary").default(false);
            table.timestamps();

            table.unique(["ip", "port"]);
            table.index(["server_id", "is_primary"]);
        })
        .await
}
