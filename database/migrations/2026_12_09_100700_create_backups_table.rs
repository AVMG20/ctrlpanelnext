use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("backups", |table| {
            table.id();
            table.uuid("uuid").unique();
            table.foreign_id("server_id").constrained().cascade_on_delete();
            table.string("name");
            table.big_integer("size_bytes").default(0);
            table.string("status").length(16).default("pending");
            table.string("checksum").nullable();
            table.timestamp("completed_at").nullable();
            table.timestamps();

            table.index(["server_id", "created_at"]);
        })
        .await
}
