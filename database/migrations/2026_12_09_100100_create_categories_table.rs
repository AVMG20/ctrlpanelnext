use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("categories", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.text("description").nullable();
            table.string("icon").nullable();
            table.string("image_path").nullable();
            table.integer("sort_order").default(0);
            table.boolean("is_visible").default(true);
            table.text("content_before").nullable();
            table.text("content_after").nullable();
            table.timestamps();

            table.index(["is_visible", "sort_order"]);
        })
        .await
}
