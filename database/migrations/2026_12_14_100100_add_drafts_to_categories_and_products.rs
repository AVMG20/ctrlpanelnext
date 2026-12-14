use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for name in ["categories", "products"] {
        tx.schema()
            .alter(name, |table| {
                table.json("draft").nullable();
                table.timestamp("draft_saved_at").nullable();
            })
            .await?;
    }

    Ok(())
}
