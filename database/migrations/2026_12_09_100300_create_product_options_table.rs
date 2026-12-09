use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_options", |table| {
            table.id();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.string("kind").length(16).default("select");
            table.string("env_key");
            table.boolean("is_required").default(true);
            table.integer("sort_order").default(0);
            table.timestamps();

            table.unique(["product_id", "env_key"]);
        })
        .await?;

    tx.schema()
        .create("product_option_values", |table| {
            table.id();
            table.foreign_id("product_option_id").constrained().cascade_on_delete();
            table.string("label");
            table.string("value");
            table.big_integer("price_per_month").default(0);
            table.boolean("is_default").default(false);
            table.integer("sort_order").default(0);
            table.timestamps();

            table.unique(["product_option_id", "value"]);
        })
        .await
}
