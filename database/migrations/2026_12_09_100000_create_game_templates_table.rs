use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("game_templates", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.text("description").nullable();
            table.string("docker_image");
            table.json("docker_images").default("[]");
            table.text("startup_command").nullable();
            table.string("stop_command").default("stop");
            table.string("ready_pattern").nullable();
            table.json("variables").default("[]");
            table.string("port_env").nullable();
            table.integer("container_port").nullable();
            table.string("protocol").length(16).default("tcp");
            table.string("data_path").default("/data");
            table.text("notes").nullable();
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await
}
