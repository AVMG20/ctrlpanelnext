use laravel::db::Transaction;

/// Plans now define memory, CPU, and disk, so addons that raised them are no longer sold.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "DELETE FROM addon_product WHERE addon_id IN \
         (SELECT id FROM addons WHERE resource IN ('memory_mb', 'disk_mb', 'cpu_percent'))",
    )
    .statement()
    .await?;
    tx.query("DELETE FROM addons WHERE resource IN ('memory_mb', 'disk_mb', 'cpu_percent')")
        .statement()
        .await?;

    tx.schema()
        .alter("addon_product", |table| {
            table.string("display").length(16).default("quantity");
            table.integer("max_quantity").nullable();
            table.big_integer("price_per_month").nullable();
        })
        .await
}
