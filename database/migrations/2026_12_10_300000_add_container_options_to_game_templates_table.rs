use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("game_templates", |table| {
            table.boolean("run_as_root").default(false);
            table.json("capabilities").default("[]");
            table.boolean("read_only_rootfs").default(false);
            table.string("console_exec").nullable();
        })
        .await
}
