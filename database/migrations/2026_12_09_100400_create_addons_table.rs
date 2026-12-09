use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("addons", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.text("description").nullable();
            table.string("resource").length(32);
            table.integer("amount");
            table.big_integer("price_per_month");
            table.integer("max_quantity").default(1);
            table.boolean("is_active").default(true);
            table.integer("sort_order").default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("addon_product", |table| {
            table.foreign_id("addon_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").constrained().cascade_on_delete();

            table.unique(["addon_id", "product_id"]);
        })
        .await
}
