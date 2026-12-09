use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notifications", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind").length(64);
            table.string("level").length(16).default("info");
            table.string("title");
            table.text("body").nullable();
            table.string("url").nullable();
            table.timestamp("read_at").nullable();
            table.timestamp("created_at");

            table.index(["user_id", "read_at"]);
        })
        .await
}
