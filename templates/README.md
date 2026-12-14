# Game templates

A game template tells CtrlPanel how to run one game: which Docker image to start, which port it listens on, where its files live, how to stop it, and which environment variables customers and products may set. Each template is one JSON file in this folder, named after its slug (`valheim.json`). Admins can import the same files from the admin area, and export any template to share it.

The format is `ctrlpanel-template/1`, described field by field in [`schema/v1.json`](schema/v1.json). Point your editor at it with `"$schema": "./schema/v1.json"` for completion and validation.

## Adding a game

1. **Find a maintained image** that installs and updates the game by itself, such as `itzg/minecraft-server`. Servers only ever run images listed in their template, and there are no install scripts: if the game needs setup, the image does it.
2. **Read the image's documentation** for its environment variables, port, data folder, and how it shuts down. Put that link in `source`.
3. **Copy the closest existing template** and change it. `minecraft-java.json` shows every common feature; `terraria-tmodloader.json` shows a console that isn't on stdin.
4. **Start it once for real** and copy `ready_pattern` from a log line the game prints when players can join.
5. **Validate** with the check described below, then import the file in the admin area (Game templates → Import template), or reseed with `laravel db:seed`. The files in this folder are built into the app, so a new file is seeded once the app has been rebuilt.

## The shape of a template

```json
{
    "$schema": "./schema/v1.json",
    "format": "ctrlpanel-template/1",
    "slug": "my-game",
    "name": "My Game",
    "description": "One sentence admins see when they pick a template.",
    "source": "https://github.com/someone/my-game-docker#environment-variables",
    "image": "someone/my-game:latest",
    "stop": { "command": "quit" },
    "ready_pattern": "Server is ready",
    "port": { "container": 27015, "protocol": "udp", "env": "SERVER_PORT" },
    "data_path": "/data",
    "variables": [
        { "key": "SERVER_NAME", "label": "Server name", "default": "{{server_name}}", "rules": "required|max:64", "editable": true }
    ]
}
```

| Field | Meaning |
| --- | --- |
| `image`, `images` | The image new servers run, and labelled alternatives customers may switch to (another Java version). |
| `startup` | Replaces the image's command. Leave it out; good images don't need it. |
| `stop` | `{ "command": "stop" }` is typed into the console; `{ "signal": "SIGTERM" }` for images that save on SIGTERM. The runtime kills the container if it hasn't stopped after a timeout. |
| `ready_pattern` | A regular expression. The server shows as running once a log line matches it. |
| `console.exec` | For games in tmux or screen: a program in the image that receives each console command as its argument. |
| `port` | `container` is the port the game listens on inside the container. With `env`, the runtime tells the game to listen on the server's public port instead. `protocol` is `tcp`, `udp`, or `tcp_udp`. |
| `data_path` | The folder with the world and config. The file manager and backups see only this folder. |
| `container` | Exceptions to the hardened defaults: `run_as_root`, extra `capabilities`, `read_only_rootfs`. Leave it out unless the image fails without it, and say why in `notes`. |
| `notes` | For admins: anything surprising about the image. |

## Variables

Every environment variable the image reads gets one entry, even ones customers never see, so a server's whole environment is visible in one place.

| Field | Meaning |
| --- | --- |
| `key` | The environment variable, in `UPPER_SNAKE_CASE`. |
| `label`, `description` | Shown in the Startup tab and the admin area. |
| `default` | The value servers start with. It may use `{{memory_mb}}`, `{{heap_mb}}` (85% of memory, for Java heaps), `{{disk_mb}}`, `{{cpu_percent}}` (100 is one core), `{{port}}`, and `{{server_name}}`. |
| `choices` | The only allowed values, each with a `label`. The default must be one of them. |
| `rules` | Validation for free input when there are no choices, such as `required|integer|between:1,100`. |
| `editable` | `true` lets customers change it any time in the Startup tab. |
| `secret` | `true` for passwords: masked in the panel. |
| `order_option` | Asks the customer when they order. See below. |

A variable without `editable` or `order_option` is fixed: the template decides, and customers can't change it.

### Order options

Some choices can't sensibly change after the server is installed: the server software, the game version, the world size. Mark those with `order_option`, and the order page asks for them. Every product built on the template inherits these options; a product can limit which choices it sells, charge extra for some of them, and pick its own default. Importing a changed template updates its products right away: new order options appear (offered when required), and options and choices the file no longer has disappear from them. New choices are sold, and a product whose default disappeared falls back to the template's.

```json
{
    "key": "TYPE",
    "label": "Server software",
    "default": "PAPER",
    "choices": [
        { "value": "PAPER", "label": "Paper" },
        { "value": "FABRIC", "label": "Fabric" }
    ],
    "order_option": { "required": true, "display": "radio", "hint": "Paper is a fast, plugin-friendly choice." }
}
```

- `required: true`: every product offers it. `false`: a product may leave it out, and servers get the default. Optional options start switched off on a product until an admin offers them.
- `display`: `select` (a dropdown, good for long lists), `radio` (cards, for a few choices), or `toggle` (exactly two choices: the first is off, the second on).
- `label` and `hint`: the question and help text on the order page, when they should differ from the variable's own.
- An order option must have `choices`. Add `editable: true` as well when customers may change it later from the Startup tab (a game version, for example).

Don't make anything a player can change in-game or in the panel an order option: difficulty, game mode, player count, and the message of the day belong in the Startup tab (`editable: true`).

## Checking a template

The app validates every file when it seeds or imports one, and refuses a file with problems, naming each one by its path (`variables.2.default`). Beyond the schema it checks that:

- the file name is `<slug>.json` and the slug is unique;
- variable keys are unique, and no variable redeclares `port.env` (the runtime sets it);
- every default is one of its variable's `choices`, and placeholders are ones listed above;
- choice values are unique and contain no `,` or `|`;
- an order option has `choices`, and a toggle has exactly two;
- `ready_pattern` is a valid regular expression.

Exporting a template from the admin area gives back a file in this format that imports unchanged.

`cargo test templates` runs the same checks over this folder.
