use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("credit_transactions", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.big_integer("amount");
            table.big_integer("balance_after");
            table.string("kind").length(32);
            table.string("description");
            table.foreign_id("server_id").nullable().constrained().null_on_delete();
            table.json("meta").nullable();
            table.timestamp("created_at");

            table.index(["user_id", "created_at"]);
            table.index(["server_id", "kind"]);
        })
        .await
}
