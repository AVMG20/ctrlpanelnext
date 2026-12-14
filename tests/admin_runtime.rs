use app::models::{Allocation, Capability, GameTemplate, Product, Server, Setting, User};
use app::settings::Network;
use app::templates::{self, TemplateFile};
use laravel::model::create;
use laravel::testing::prelude::*;

fn template_form(slug: &str) -> serde_json::Value {
    json!({
        "name": "Minecraft",
        "slug": slug,
        "docker_image": "itzg/minecraft-server:latest",
        "docker_images": [{ "label": "Java 17", "image": "itzg/minecraft-server:java17" }],
        "startup_command": null,
        "stop_command": "stop",
        "ready_pattern": "Done \\([0-9.]+s\\)!",
        "variables": [
            { "key": "EULA", "label": "EULA", "default": "TRUE", "user_editable": false, "rules": "required|in:TRUE" },
            { "key": "MOTD", "label": "MOTD", "default": "Hello", "user_editable": true, "rules": "max:120" },
        ],
        "port_env": "SERVER_PORT",
        "container_port": 25565,
        "protocol": "tcp",
        "data_path": "/data",
        "run_as_root": false,
        "capabilities": ["CHOWN"],
        "read_only_rootfs": true,
        "console_exec": null,
        "notes": null,
        "is_active": true,
    })
}

#[laravel::test]
async fn customers_cannot_manage_templates_or_ports(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    app.get("/admin/game-templates/create")
        .acting_as(&customer)
        .await
        .assert_client_error();
    app.post("/admin/game-templates")
        .acting_as(&customer)
        .json(template_form("minecraft"))
        .await
        .assert_client_error();
    app.post("/admin/allocations")
        .acting_as(&customer)
        .json(json!({ "ip": "0.0.0.0", "start": 30000, "end": 30010 }))
        .await
        .assert_client_error();

    assert_eq!(GameTemplate::query().count().await?, 0);
    assert_eq!(Allocation::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn admins_create_and_edit_templates(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/admin/game-templates/create")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/GameTemplates/Form")
        .has("capabilities");

    app.post("/admin/game-templates")
        .acting_as(&admin)
        .json(template_form("minecraft"))
        .await
        .assert_redirect_to("/admin/game-templates");

    let template = GameTemplate::query()
        .filter(GameTemplate::slug.eq("minecraft"))
        .first()
        .await?
        .expect("created");
    assert_eq!(template.variables.len(), 2);
    assert!(template.variables[1].user_editable);
    assert_eq!(*template.capabilities, [Capability::Chown]);
    assert!(template.read_only_rootfs);
    assert_eq!(template.docker_images[0].image, "itzg/minecraft-server:java17");

    let mut form = template_form("minecraft");
    form["name"] = json!("Minecraft Java");
    form["run_as_root"] = json!(true);
    app.put(format!("/admin/game-templates/{}", template.id))
        .acting_as(&admin)
        .json(form)
        .await
        .assert_redirect_to("/admin/game-templates");

    let template = GameTemplate::find_or_fail(template.id).await?;
    assert_eq!(template.name, "Minecraft Java");
    assert!(template.run_as_root);

    Ok(())
}

#[laravel::test]
async fn templates_are_validated_before_they_reach_docker(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(GameTemplate::factory() { slug: "taken" }).await?;

    let mut form = template_form("taken");
    form["docker_image"] = json!("Evil Image; rm -rf /");
    form["data_path"] = json!("relative/path");
    form["capabilities"] = json!(["SYS_ADMIN"]);
    app.post("/admin/game-templates")
        .acting_as(&admin)
        .json(form)
        .await
        .assert_unprocessable()
        .assert_invalid(&["docker_image", "data_path", "capabilities.0"]);

    let mut form = template_form("taken");
    form["variables"][0]["key"] = json!("BAD KEY");
    form["variables"][1]["rules"] = json!("exists:users");
    form["ready_pattern"] = json!("Done (");
    form["startup_command"] = json!("java -jar {{MISSING}}");
    app.post("/admin/game-templates")
        .acting_as(&admin)
        .json(form)
        .await
        .assert_unprocessable()
        .assert_invalid(&[
            "slug",
            "variables.0.key",
            "variables.1.rules",
            "ready_pattern",
            "startup_command",
        ]);

    assert_eq!(GameTemplate::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn templates_in_use_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let used = GameTemplate::factory().create().await?;
    create!(Product::factory() { game_template: &used }).await?;
    let unused = GameTemplate::factory().create().await?;

    app.delete(format!("/admin/game-templates/{}", used.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.delete(format!("/admin/game-templates/{}", unused.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert!(GameTemplate::find(used.id).await?.is_some());
    assert!(GameTemplate::find(unused.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn admins_add_and_remove_ports(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/allocations")
        .acting_as(&admin)
        .json(json!({ "ip": "10.0.0.5", "start": 30000, "end": 30009 }))
        .await
        .assert_redirect();
    app.post("/admin/allocations")
        .acting_as(&admin)
        .json(json!({ "ip": "10.0.0.5", "start": 30005, "end": 30014 }))
        .await
        .assert_redirect();
    assert_eq!(Allocation::query().count().await?, 15, "existing ports are skipped");

    app.post("/admin/allocations")
        .acting_as(&admin)
        .json(json!({ "ip": "not-an-ip", "start": 30020, "end": 30010 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ip", "end"]);
    app.post("/admin/allocations")
        .acting_as(&admin)
        .json(json!({ "ip": "10.0.0.5", "start": 1024, "end": 65535 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["end"]);

    let free = Allocation::query()
        .order_by(Allocation::port)
        .first()
        .await?
        .expect("a port");
    let server = Server::factory().create().await?;
    let held = create!(Allocation {
        ip: free.ip,
        port: 31000_u16,
        server: &server
    })
    .await?;

    app.delete(format!("/admin/allocations/{}", free.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.delete(format!("/admin/allocations/{}", held.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert!(Allocation::find(free.id).await?.is_none());
    assert!(Allocation::find(held.id).await?.is_some(), "ports a server holds stay");

    app.get("/admin/allocations")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Allocations/Index")
        .has("network")
        .has_count("allocations", 15)
        .equals("allocations.14.port", 31000)
        .equals("allocations.14.server.uuid", server.uuid.to_string())
        .equals("allocations.0.server", json!(null));

    Ok(())
}

#[laravel::test]
async fn admins_set_the_bind_ip(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.put("/admin/allocations/network")
        .acting_as(&admin)
        .json(json!({ "bind_ip": "203.0.113.10", "public_host": "play.example.com" }))
        .await
        .assert_redirect();

    let network = Setting::get::<Network>().await?;
    assert_eq!(network.bind_ip, "203.0.113.10");
    assert_eq!(network.public_host, "play.example.com");

    Ok(())
}

#[laravel::test]
async fn saving_a_bundled_template_unchanged_keeps_its_file(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    for file in templates::bundled()? {
        let template = templates::save(&file).await?;
        let form = serde_json::to_value(&template)?;

        app.put(format!("/admin/game-templates/{}", template.id))
            .acting_as(&admin)
            .json(form)
            .await
            .assert_redirect_to("/admin/game-templates");

        let saved = GameTemplate::find_or_fail(template.id).await?;
        assert_eq!(
            TemplateFile::from(&saved),
            TemplateFile::from(&template),
            "{}",
            file.slug
        );
    }

    Ok(())
}
