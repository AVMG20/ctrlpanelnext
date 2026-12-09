use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("servers", |table| {
            table.id();
            table.uuid("uuid").unique();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").nullable().constrained().null_on_delete();
            table.foreign_id("game_template_id").constrained().restrict_on_delete();
            table.string("name");
            table.string("status").length(32).default("installing");
            table.integer("memory_mb");
            table.integer("cpu_percent");
            table.integer("disk_mb");
            table.integer("swap_mb").default(0);
            table.integer("port_limit").default(1);
            table.integer("backup_limit").default(0);
            table.integer("database_limit").nullable();
            table.big_integer("price_per_month");
            table.json("environment").default("{}");
            table.json("configuration").default("{}");
            table.string("image");
            table.string("container_id").nullable();
            table.timestamp("billed_until").nullable();
            table.timestamp("suspended_at").nullable();
            table.timestamp("cancelled_at").nullable();
            table.timestamps();

            table.index(["status", "billed_until"]);
        })
        .await
}
