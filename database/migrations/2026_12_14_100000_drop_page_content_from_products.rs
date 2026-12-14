use laravel::db::Transaction;

/// Order pages no longer carry their own rich text; the category page speaks for all its plans.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("products", |table| {
            table.drop_column(["content_before", "content_after"]);
        })
        .await
}
