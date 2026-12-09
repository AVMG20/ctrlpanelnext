use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("products", |table| {
            table.id();
            table.foreign_id("category_id").constrained().restrict_on_delete();
            table.foreign_id("game_template_id").constrained().restrict_on_delete();
            table.string("name");
            table.string("slug").unique();
            table.string("short_description").length(500).nullable();
            table.text("content_before").nullable();
            table.text("content_after").nullable();
            table.string("badge").length(32).nullable();
            table.integer("memory_mb");
            table.integer("cpu_percent");
            table.integer("disk_mb");
            table.integer("swap_mb").default(0);
            table.integer("port_limit").default(1);
            table.integer("backup_limit").default(0);
            table.integer("database_limit").nullable();
            table.big_integer("price_per_month");
            table.big_integer("setup_fee").default(0);
            table.boolean("is_visible").default(true);
            table.boolean("is_featured").default(false);
            table.integer("stock").nullable();
            table.integer("sort_order").default(0);
            table.timestamps();

            table.index(["category_id", "is_visible", "sort_order"]);
        })
        .await
}
