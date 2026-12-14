//! What each simulated game prints and keeps on disk: boot logs that end in the line its template
//! waits for, replies to the usual console commands, shutdown logs, a small starter file tree, and
//! how busy it keeps a container.

use std::collections::BTreeMap;

use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

pub type Env = BTreeMap<String, String>;

/// The games the bundled templates run, told apart by image, and one for any other image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Game {
    MinecraftJava,
    MinecraftBedrock,
    Valheim,
    Terraria,
    Palworld,
    Generic,
}

/// How busy a running game keeps its container, as shares of its limits.
pub struct Profile {
    pub cpu: (f64, f64),
    pub memory: (f64, f64),
    /// Roughly how long the boot log takes, in milliseconds; resource use spikes until then.
    pub boot_ms: i64,
}

/// Output lines with the Unix millisecond each one appears at.
pub struct Script {
    cursor: i64,
    pub lines: Vec<(i64, String)>,
}

impl Script {
    pub fn starting_at(at: i64) -> Self {
        Self {
            cursor: at,
            lines: Vec::new(),
        }
    }

    /// Adds a line `after` milliseconds after the previous one, filling in `{time}` (`10:04:31`),
    /// `{datetime}` (`2026-12-14 10:04:31:207`), `{syslog}` (`Dec 14 10:04:31`), and `{usdate}`
    /// (`12/14/2026 10:04:31`) with when it appears.
    pub fn line(&mut self, after: i64, text: impl AsRef<str>) -> &mut Self {
        self.cursor += after;
        let text = stamp(text.as_ref(), self.cursor);
        self.lines.push((self.cursor, text));
        self
    }

    pub fn end(&self) -> i64 {
        self.cursor
    }
}

impl Game {
    pub fn from_image(image: &str) -> Self {
        let image = image.to_ascii_lowercase();

        if image.contains("minecraft-bedrock") {
            Self::MinecraftBedrock
        } else if image.contains("minecraft") {
            Self::MinecraftJava
        } else if image.contains("valheim") {
            Self::Valheim
        } else if image.contains("tmodloader") || image.contains("terraria") {
            Self::Terraria
        } else if image.contains("palworld") {
            Self::Palworld
        } else {
            Self::Generic
        }
    }

    pub fn profile(self) -> Profile {
        match self {
            Self::MinecraftJava => Profile {
                cpu: (0.08, 0.16),
                memory: (0.55, 0.15),
                boot_ms: 6_600,
            },
            Self::MinecraftBedrock => Profile {
                cpu: (0.03, 0.08),
                memory: (0.18, 0.1),
                boot_ms: 3_200,
            },
            Self::Valheim => Profile {
                cpu: (0.14, 0.16),
                memory: (0.4, 0.15),
                boot_ms: 11_000,
            },
            Self::Terraria => Profile {
                cpu: (0.05, 0.1),
                memory: (0.25, 0.15),
                boot_ms: 8_000,
            },
            Self::Palworld => Profile {
                cpu: (0.18, 0.17),
                memory: (0.55, 0.2),
                boot_ms: 12_000,
            },
            Self::Generic => Profile {
                cpu: (0.05, 0.15),
                memory: (0.3, 0.15),
                boot_ms: 3_000,
            },
        }
    }

    /// A console command the game itself quits on, besides its template's stop command.
    pub fn quit_command(self) -> Option<&'static str> {
        match self {
            Self::MinecraftJava | Self::MinecraftBedrock => Some("stop"),
            Self::Terraria => Some("exit"),
            Self::Valheim | Self::Palworld | Self::Generic => None,
        }
    }

    pub fn boot(self, script: &mut Script, env: &Env, image: &str) {
        match self {
            Self::MinecraftJava => java_boot(script, env),
            Self::MinecraftBedrock => bedrock_boot(script, env),
            Self::Valheim => valheim_boot(script, env),
            Self::Terraria => terraria_boot(script, env),
            Self::Palworld => palworld_boot(script, env),
            Self::Generic => {
                script
                    .line(200, format!("[{{time}}] Starting {image}"))
                    .line(600, "[{time}] Loading configuration")
                    .line(900, "[{time}] Preparing the world")
                    .line(1_200, "[{time}] Server started");
            }
        }
    }

    pub fn reply(self, script: &mut Script, env: &Env, command: &str) {
        let command = command.trim().trim_start_matches('/');
        let (verb, rest) = command.split_once(' ').unwrap_or((command, ""));
        let verb = verb.to_ascii_lowercase();

        match self {
            Self::MinecraftJava => java_reply(script, env, &verb, rest.trim(), command),
            Self::MinecraftBedrock => bedrock_reply(script, env, &verb, rest.trim(), command),
            Self::Terraria => terraria_reply(script, env, &verb, rest.trim()),
            Self::Valheim => {
                script.line(
                    120,
                    "{syslog} valheim-server: Valheim reads no console commands; use the in-game console as an admin",
                );
            }
            Self::Palworld => {
                script.line(
                    120,
                    "Palworld takes admin commands over RCON; this console shows its output",
                );
            }
            Self::Generic => {
                script.line(120, format!("[{{time}}] Unknown command: {verb}"));
            }
        }
    }

    pub fn shutdown(self, script: &mut Script, env: &Env) {
        match self {
            Self::MinecraftJava => {
                let lines = [
                    "Stopping the server",
                    "Stopping server",
                    "Saving players",
                    "Saving worlds",
                    "Saving chunks for level 'ServerLevel[world]'/minecraft:overworld",
                    "Saving chunks for level 'ServerLevel[world]'/minecraft:the_nether",
                    "Saving chunks for level 'ServerLevel[world]'/minecraft:the_end",
                    "ThreadedAnvilChunkStorage (world): All chunks are saved",
                    "ThreadedAnvilChunkStorage: All dimensions are saved",
                ];
                for line in lines {
                    script.line(110, format!("[{{time}}] [Server thread/INFO]: {line}"));
                }
            }
            Self::MinecraftBedrock => {
                script
                    .line(120, "[{datetime} INFO] Server stop requested.")
                    .line(200, "[{datetime} INFO] Stopping server...")
                    .line(400, "Quit correctly");
            }
            Self::Valheim => {
                let world = var(env, "WORLD_NAME", "Dedicated");
                script
                    .line(120, "{syslog} valheim-server: Received signal SIGTERM")
                    .line(
                        300,
                        format!("{{syslog}} valheim-server: {{usdate}}: World saved ( 287.412ms ) ({world})"),
                    )
                    .line(200, "{syslog} valheim-server: {usdate}: Net scene destroyed")
                    .line(150, "{syslog} valheim-server: Server shut down");
            }
            Self::Terraria => {
                script
                    .line(120, "Saving world data: 100%")
                    .line(250, "Validating world save: 100%")
                    .line(150, "Backing up world file")
                    .line(150, "Server shutting down.");
            }
            Self::Palworld => {
                script
                    .line(120, "Received SIGTERM, shutting down the server")
                    .line(400, "Shutdown handler: initialize.")
                    .line(300, "Server stopped.");
            }
            Self::Generic => {
                script.line(150, "[{time}] Shutting down").line(300, "[{time}] Bye");
            }
        }
    }

    /// A small file tree for a new server's data directory: paths ending in `/` are directories.
    pub fn starter_files(self, env: &Env, seed: u64) -> Vec<(String, Vec<u8>)> {
        let mut files = Files { seed, list: Vec::new() };

        match self {
            Self::MinecraftJava => java_files(&mut files, env),
            Self::MinecraftBedrock => bedrock_files(&mut files, env),
            Self::Valheim => valheim_files(&mut files, env),
            Self::Terraria => terraria_files(&mut files, env),
            Self::Palworld => palworld_files(&mut files, env),
            Self::Generic => {
                files
                    .text("README.txt", "This server's files live here.\n")
                    .text("server.cfg", "name = \"Game server\"\nmax_players = 16\n")
                    .text("logs/latest.log", "[08:00:00] Server started\n")
                    .dir("data/");
            }
        }

        files.list
    }
}

/// The first line the template's ready pattern matches, made from the pattern itself when it's
/// close to plain text.
pub fn ready_line(pattern: &regex::Regex) -> Option<String> {
    let plain: String = {
        let source = pattern.as_str().trim_start_matches('^').trim_end_matches('$');
        let mut chars = source.chars();
        let mut plain = String::new();
        while let Some(char) = chars.next() {
            match char {
                '\\' => plain.extend(chars.next()),
                _ => plain.push(char),
            }
        }
        plain
    };

    [
        plain.as_str(),
        "Server started",
        "Done (4.200s)! For help, type \"help\"",
    ]
    .into_iter()
    .find(|candidate| pattern.is_match(candidate))
    .map(str::to_owned)
}

fn java_boot(script: &mut Script, env: &Env) {
    let kind = var(env, "TYPE", "VANILLA").to_ascii_uppercase();
    let version = version(env, "1.21.4");
    let memory = var(env, "MEMORY", "1G");
    let port = var(env, "SERVER_PORT", "25565");
    let paper = kind == "PAPER";

    script
        .line(
            150,
            "[init] Running as uid=1000 gid=1000 with /data as 'drwxr-x--- 1000 1000 /data'",
        )
        .line(120, format!("[init] Resolving type given {kind}"));
    if paper {
        script.line(500, format!("[init] Downloading Paper {version} (build 232)"));
    } else {
        script.line(500, format!("[init] Downloading {version} server jar"));
    }
    script
        .line(
            350,
            format!("[init] Setting initial memory to {memory} and max to {memory}"),
        )
        .line(100, "[init] Starting the Minecraft server...");
    let launched = script.end();

    let thread = if paper { "ServerMain" } else { "main" };
    if paper {
        script
            .line(400, "[{time}] [ServerMain/INFO]: [bootstrap] Running Java 21 (OpenJDK 64-Bit Server VM 21.0.5+11-LTS; Eclipse Adoptium Temurin-21.0.5+11) on Linux 6.8.0 (amd64)")
            .line(60, format!("[{{time}}] [ServerMain/INFO]: [bootstrap] Loading Paper {version}-232-ver/{version}@f6a9ba1 (2026-11-02T18:54:42Z) for Minecraft {version}"));
    }
    script
        .line(500, format!("[{{time}}] [{thread}/INFO]: Environment: Environment[sessionHost=https://sessionserver.mojang.com, servicesHost=https://api.minecraftservices.com, name=PROD]"))
        .line(700, format!("[{{time}}] [{thread}/INFO]: Loaded 1373 recipes"))
        .line(150, format!("[{{time}}] [{thread}/INFO]: Loaded 1481 advancements"))
        .line(300, format!("[{{time}}] [Server thread/INFO]: Starting minecraft server version {version}"))
        .line(10, "[{time}] [Server thread/INFO]: Loading properties")
        .line(10, "[{time}] [Server thread/INFO]: Default game type: SURVIVAL")
        .line(10, "[{time}] [Server thread/INFO]: Generating keypair")
        .line(80, format!("[{{time}}] [Server thread/INFO]: Starting Minecraft server on *:{port}"))
        .line(40, "[{time}] [Server thread/INFO]: Using epoll channel type");
    if paper {
        script.line(120, format!("[{{time}}] [Server thread/INFO]: This server is running Paper version {version}-232-ver/{version}@f6a9ba1 (Implementing API version {version}-R0.1-SNAPSHOT)"));
    }
    script
        .line(150, "[{time}] [Server thread/INFO]: Preparing level \"world\"")
        .line(
            900,
            "[{time}] [Server thread/INFO]: Preparing start region for dimension minecraft:overworld",
        )
        .line(400, "[{time}] [Worker-Main-2/INFO]: Preparing spawn area: 0%")
        .line(500, "[{time}] [Worker-Main-2/INFO]: Preparing spawn area: 51%")
        .line(500, "[{time}] [Worker-Main-2/INFO]: Preparing spawn area: 100%")
        .line(80, "[{time}] [Server thread/INFO]: Time elapsed: 1612 ms");

    let took = (script.end() + 90 - launched) as f64 / 1000.0;
    script.line(
        90,
        format!("[{{time}}] [Server thread/INFO]: Done ({took:.3}s)! For help, type \"help\""),
    );
}

fn java_reply(script: &mut Script, env: &Env, verb: &str, rest: &str, command: &str) {
    let info = |text: String| format!("[{{time}}] [Server thread/INFO]: {text}");
    let first = rest.split_whitespace().next().unwrap_or_default();

    let lines: Vec<String> = match verb {
        "help" | "?" => [
            "/advancement (grant|revoke)",
            "/ban <targets> [<reason>]",
            "/difficulty [peaceful|easy|normal|hard]",
            "/gamemode <gamemode> [<target>]",
            "/give <targets> <item> [<count>]",
            "/kick <targets> [<reason>]",
            "/list [uuids]",
            "/op <targets>",
            "/save-all [flush]",
            "/say <message>",
            "/seed",
            "/stop",
            "/time (add|query|set)",
            "/weather (clear|rain|thunder) [<duration>]",
            "/whitelist (add|list|off|on|reload|remove)",
        ]
        .into_iter()
        .map(|line| info(line.to_owned()))
        .collect(),
        "list" => vec![info(format!(
            "There are 0 of a max of {} players online: ",
            var(env, "MAX_PLAYERS", "20")
        ))],
        "say" if !rest.is_empty() => vec![info(format!("[Server] {rest}"))],
        "seed" => vec![info(format!("Seed: [{}]", seed_number(env)))],
        "op" if !first.is_empty() => vec![info(format!("Made {first} a server operator"))],
        "deop" if !first.is_empty() => vec![info(format!("Made {first} no longer a server operator"))],
        "whitelist" => match (first, rest.split_whitespace().nth(1)) {
            ("on", _) => vec![info("Whitelist is now turned on".into())],
            ("off", _) => vec![info("Whitelist is now turned off".into())],
            ("list", _) => vec![info("There are no whitelisted players".into())],
            ("add", Some(player)) => vec![info(format!("Added {player} to the whitelist"))],
            ("remove", Some(player)) => vec![info(format!("Removed {player} from the whitelist"))],
            _ => unknown_java(command),
        },
        "time" => match (first, rest.split_whitespace().nth(1)) {
            ("set", Some(time)) => {
                let ticks = match time {
                    "day" => "1000".to_owned(),
                    "noon" => "6000".to_owned(),
                    "night" => "13000".to_owned(),
                    "midnight" => "18000".to_owned(),
                    other => other.to_owned(),
                };
                vec![info(format!("Set the time to {ticks}"))]
            }
            ("query", Some(_)) => vec![info("The time is 4127".into())],
            _ => unknown_java(command),
        },
        "weather" => match first {
            "clear" => vec![info("Set the weather to clear".into())],
            "rain" => vec![info("Set the weather to rain".into())],
            "thunder" => vec![info("Set the weather to rain & thunder".into())],
            _ => unknown_java(command),
        },
        "difficulty" if !first.is_empty() => {
            vec![info(format!("The difficulty has been set to {}", capitalized(first)))]
        }
        "difficulty" => vec![info(format!(
            "The difficulty is {}",
            capitalized(var(env, "DIFFICULTY", "normal"))
        ))],
        "save-all" => vec![
            info("Saving the game (this may take a moment!)".into()),
            info("Saved the game".into()),
        ],
        "kick" | "ban" | "gamemode" | "give" | "tp" | "teleport" => vec![info("No player was found".into())],
        _ => unknown_java(command),
    };

    for line in lines {
        script.line(40, line);
    }
}

fn unknown_java(command: &str) -> Vec<String> {
    vec![
        "[{time}] [Server thread/INFO]: Unknown or incomplete command, see below for error".to_owned(),
        format!("[{{time}}] [Server thread/INFO]: {command}<--[HERE]"),
    ]
}

fn bedrock_boot(script: &mut Script, env: &Env) {
    let version = version(env, "1.21.51.02");
    let level = var(env, "SERVER_NAME", "Bedrock level");
    let mode = var(env, "GAMEMODE", "survival").to_ascii_lowercase();
    let difficulty = var(env, "DIFFICULTY", "normal").to_ascii_lowercase();
    let port = var(env, "SERVER_PORT", "19132");
    let mode = match mode.as_str() {
        "creative" => "1 Creative",
        "adventure" => "2 Adventure",
        _ => "0 Survival",
    };
    let difficulty = match difficulty.as_str() {
        "peaceful" => "0 PEACEFUL",
        "easy" => "1 EASY",
        "hard" => "3 HARD",
        _ => "2 NORMAL",
    };

    script
        .line(150, format!("Looking up latest Bedrock server version... {version}"))
        .line(300, format!("Starting Bedrock server version {version}..."))
        .line(300, "[{datetime} INFO] Starting Server")
        .line(5, format!("[{{datetime}} INFO] Version: {version}"))
        .line(5, "[{datetime} INFO] Session ID: 5f3a2d1e-8c47-4b9a-a1d2-6e0f9b7c3a41")
        .line(5, "[{datetime} INFO] Build ID: 30109372")
        .line(5, "[{datetime} INFO] Branch: r/21_u5")
        .line(5, "[{datetime} INFO] Configuration: Publish")
        .line(5, format!("[{{datetime}} INFO] Level Name: {level}"))
        .line(30, "[{datetime} INFO] No CDN config file found for dedicated server")
        .line(10, format!("[{{datetime}} INFO] Game mode: {mode}"))
        .line(5, format!("[{{datetime}} INFO] Difficulty: {difficulty}"))
        .line(300, "[{datetime} INFO] Content logging to console is enabled.")
        .line(700, format!("[{{datetime}} INFO] Opening level 'worlds/{level}/db'"))
        .line(600, "[{datetime} INFO] [SERVER] Pack Stack - None")
        .line(
            400,
            format!("[{{datetime}} INFO] IPv4 supported, port: {port}: Used for gameplay and LAN discovery"),
        )
        .line(5, "[{datetime} INFO] IPv6 supported, port: 19133: Used for gameplay")
        .line(300, "[{datetime} INFO] Server started.");
}

fn bedrock_reply(script: &mut Script, env: &Env, verb: &str, rest: &str, command: &str) {
    let lines: Vec<String> = match verb {
        "help" | "?" => [
            "§2--- Showing help page 1 of 9 (/help <page>) ---",
            "/allowlist <add|remove> <name: string>",
            "/difficulty <difficulty: Difficulty>",
            "/gamemode <gameMode: GameMode> [player: target]",
            "/kick <name: target> [reason: message]",
            "/list",
            "/op <player: target>",
            "/say <message: message>",
            "/stop",
            "/time <set|add|query> <amount: int>",
            "/weather <clear|rain|thunder> [duration: int]",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        "list" => vec![
            format!(
                "[{{datetime}} INFO] There are 0/{} players online:",
                var(env, "MAX_PLAYERS", "10")
            ),
            String::new(),
        ],
        "say" if !rest.is_empty() => vec![format!("[{{datetime}} INFO] [Server] {rest}")],
        "time" if rest.starts_with("set") => vec![format!(
            "[{{datetime}} INFO] Set the time to {}",
            rest.split_whitespace().nth(1).unwrap_or("0")
        )],
        "weather" if !rest.is_empty() => vec![format!("[{{datetime}} INFO] Changing to {rest} weather")],
        "op" if !rest.is_empty() => vec!["[{datetime} INFO] No targets matched selector".to_owned()],
        _ => vec![format!(
            "[{{datetime}} INFO] Unknown command: {command}. Please check that the command exists and that you have permission to use it."
        )],
    };

    for line in lines {
        script.line(40, line);
    }
}

fn valheim_boot(script: &mut Script, env: &Env) {
    let world = var(env, "WORLD_NAME", "Dedicated");
    let name = var(env, "SERVER_NAME", "Valheim server");

    script
        .line(100, "{datetime} INFO Set uid to user 0 succeeded")
        .line(20, "{datetime} INFO supervisord started with pid 1")
        .line(800, "{datetime} INFO spawned: 'valheim-updater' with pid 54")
        .line(300, "{syslog} valheim-updater: Downloading/updating/validating Valheim server from Steam")
        .line(2_400, "{syslog} valheim-updater: Success! App '896660' fully installed.")
        .line(200, "{syslog} valheim-updater: Valheim server is not running - starting")
        .line(300, format!("{{syslog}} valheim-server: Starting server {name}"))
        .line(1_800, "{syslog} valheim-server: {usdate}: Valheim version: l-0.219.16 (network version 34)")
        .line(500, "{syslog} valheim-server: {usdate}: Steam game server initialized")
        .line(700, format!("{{syslog}} valheim-server: {{usdate}}: Load world: {world} ({world})"))
        .line(900, "{syslog} valheim-server: {usdate}: Initializing world generator seed:Wq9aC4mXeL ( 1204561842 )  menu:False  worldgen version:2")
        .line(1_300, "{syslog} valheim-server: {usdate}: DungeonDB Start 2153")
        .line(800, "{syslog} valheim-server: {usdate}: Game server connected");
}

fn terraria_boot(script: &mut Script, env: &Env) {
    let world = var(env, "TMOD_WORLDNAME", "World");
    let mods = var(env, "TMOD_ENABLEDMODS", "");

    script
        .line(100, "Running tModLoader v2024.11.3.0 dedicated server")
        .line(600, "Finding Mods...");
    for id in mods.split(',').map(str::trim).filter(|id| !id.is_empty()).take(4) {
        script.line(200, format!("Loading mod: {id}"));
    }
    script
        .line(400, "Sandboxing: ModLoader")
        .line(500, "Instantiating Mods...")
        .line(400, "Initializing: ModLoader v2024.11.3.0")
        .line(500, "Adding Recipes...")
        .line(600, "Resetting game objects")
        .line(400, "Loading world data: 1%")
        .line(500, "Loading world data: 58%")
        .line(400, "Loading world data: 100%")
        .line(300, "Validating world save: 100%")
        .line(500, "Settling liquids: 100%")
        .line(200, format!("Loading world \"{world}\""))
        .line(300, "Listening on port 7777")
        .line(50, "Type 'help' for a list of commands.")
        .line(50, ": Server started");
}

fn terraria_reply(script: &mut Script, env: &Env, verb: &str, rest: &str) {
    let lines: Vec<String> = match verb {
        "help" => [
            "Available commands:",
            "help                Displays a list of commands.",
            "playing             Shows the list of players.",
            "clear               Clear the console window.",
            "exit                Shutdown the server and save.",
            "exit-nosave         Shutdown the server without saving.",
            "save                Save the game world.",
            "kick <player>       Kicks a player from the server.",
            "ban <player>        Bans a player from the server.",
            "password            Show password.",
            "motd                Print MOTD.",
            "say <words>         Send a message.",
            "time                Display game time.",
            "dawn / noon / dusk / midnight   Change time.",
            "settle              Settle all water.",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        "playing" => vec!["No players connected.".to_owned()],
        "say" if !rest.is_empty() => vec![format!("<Server> {rest}")],
        "save" => vec![
            "Saving world data: 100%".to_owned(),
            "Validating world save: 100%".to_owned(),
        ],
        "motd" => vec![format!("MOTD: {}", var(env, "TMOD_MOTD", "Welcome!"))],
        "password" => match var(env, "TMOD_PASS", "") {
            "" => vec!["No password set.".to_owned()],
            _ => vec!["Password: ********".to_owned()],
        },
        "time" => vec!["Time: 4:30 PM".to_owned()],
        "dawn" | "noon" | "dusk" | "midnight" => vec![format!("Set time to {verb}.")],
        "settle" => vec!["Settling liquids: 100%".to_owned()],
        "kick" | "ban" => vec![format!("Invalid player: {rest}")],
        _ => vec!["Invalid command.".to_owned()],
    };

    for line in lines {
        script.line(40, format!(": {line}"));
    }
}

fn palworld_boot(script: &mut Script, env: &Env) {
    let name = var(env, "SERVER_NAME", "Palworld server");
    let players = var(env, "PLAYERS", "16");

    script
        .line(100, "*****EXECUTING USERMOD*****")
        .line(200, "usermod: no changes")
        .line(300, "*****GENERATING CONFIG*****")
        .line(200, "Compiling PalWorldSettings.ini...")
        .line(300, "*****STARTING INSTALL/UPDATE*****")
        .line(600, "Redirecting stderr to '/home/steam/Steam/logs/stderr.txt'")
        .line(400, "[  0%] Checking for available updates...")
        .line(900, "[----] Verifying installation...")
        .line(600, "Steam Console Client (c) Valve Corporation - version 1733265492")
        .line(
            1_400,
            " Update state (0x5) verifying install, progress: 47.31 (1937468104 / 4095219820)",
        )
        .line(1_600, "Success! App '2394010' fully installed.")
        .line(300, "*****STARTING SERVER*****")
        .line(100, "Setting Community=false")
        .line(50, format!("Setting server name to {name}"))
        .line(50, format!("Setting max-players to {players}"))
        .line(1_200, "[S_API] SteamAPI_Init(): Loaded local 'steamclient.so' OK.")
        .line(800, "Setting breakpad minidump AppID = 2394010")
        .line(1_100, "Running Palworld dedicated server on :8211");
}

struct Files {
    seed: u64,
    list: Vec<(String, Vec<u8>)>,
}

impl Files {
    fn text(&mut self, path: &str, contents: impl Into<String>) -> &mut Self {
        self.list.push((path.to_owned(), contents.into().into_bytes()));
        self
    }

    /// A file of `size` bytes of world data, made up but the same for the same server.
    fn data(&mut self, path: &str, size: usize) -> &mut Self {
        let mut state = self.seed ^ hash(path);
        let bytes = (0..size)
            .map(|_| {
                state = splitmix(state);
                state as u8
            })
            .collect();
        self.list.push((path.to_owned(), bytes));
        self
    }

    fn dir(&mut self, path: &str) -> &mut Self {
        self.list.push((path.to_owned(), Vec::new()));
        self
    }
}

fn java_files(files: &mut Files, env: &Env) {
    let kind = var(env, "TYPE", "VANILLA").to_ascii_uppercase();
    let properties = format!(
        "#Minecraft server properties\nallow-flight=false\ndifficulty={}\nenable-command-block=false\nenable-rcon=false\ngamemode=survival\nlevel-name=world\nlevel-seed=\nmax-players={}\nmotd={}\nonline-mode={}\npvp=true\nserver-port={}\nspawn-protection=16\nview-distance=10\nsimulation-distance=10\nwhite-list=false\n",
        var(env, "DIFFICULTY", "normal"),
        var(env, "MAX_PLAYERS", "20"),
        var(env, "MOTD", "A Minecraft server"),
        var(env, "ONLINE_MODE", "TRUE").to_ascii_lowercase(),
        var(env, "SERVER_PORT", "25565"),
    );

    files
        .text(
            "eula.txt",
            "#By changing the setting below to TRUE you are indicating your agreement to our EULA (https://aka.ms/MinecraftEULA).\neula=true\n",
        )
        .text("server.properties", properties)
        .text("ops.json", "[]\n")
        .text("whitelist.json", "[]\n")
        .text("banned-players.json", "[]\n")
        .text("banned-ips.json", "[]\n")
        .text("usercache.json", "[]\n")
        .data("world/level.dat", 1_184)
        .text("world/session.lock", "\u{2603}")
        .data("world/region/r.0.0.mca", 12_288)
        .data("world/region/r.-1.0.mca", 8_192)
        .data("world/region/r.0.-1.mca", 8_192)
        .data("world/DIM-1/region/r.0.0.mca", 4_096)
        .data("world/DIM1/region/r.0.0.mca", 4_096)
        .data("world/data/raids.dat", 96)
        .dir("world/playerdata/")
        .text(
            "logs/latest.log",
            "[08:00:01] [Server thread/INFO]: Starting minecraft server version 1.21.4\n[08:00:07] [Server thread/INFO]: Done (5.912s)! For help, type \"help\"\n[11:42:13] [Server thread/INFO]: Stopping the server\n",
        );

    match kind.as_str() {
        "FABRIC" | "FORGE" | "NEOFORGE" | "QUILT" => {
            files.dir("mods/").dir("config/");
        }
        "PAPER" | "PURPUR" | "SPIGOT" | "BUKKIT" => {
            files
                .dir("plugins/")
                .text("bukkit.yml", "settings:\n  allow-end: true\n  warn-on-overload: true\nspawn-limits:\n  monsters: 70\n  animals: 10\n")
                .text("spigot.yml", "settings:\n  restart-on-crash: false\n  timeout-time: 60\nworld-settings:\n  default:\n    view-distance: default\n")
                .text("config/paper-global.yml", "_version: 29\nchunk-loading-basic:\n  player-max-chunk-send-rate: 75.0\nconsole:\n  enable-brigadier-completions: true\n");
        }
        _ => {
            files.dir("plugins/");
        }
    }
}

fn bedrock_files(files: &mut Files, env: &Env) {
    let level = var(env, "SERVER_NAME", "Bedrock level").to_owned();
    let properties = format!(
        "server-name={level}\ngamemode={}\ndifficulty={}\nallow-cheats={}\nmax-players={}\nonline-mode=true\nallow-list=false\nserver-port={}\nserver-portv6=19133\nview-distance=32\ntick-distance=4\nlevel-name={level}\n",
        var(env, "GAMEMODE", "survival"),
        var(env, "DIFFICULTY", "normal"),
        var(env, "ALLOW_CHEATS", "false"),
        var(env, "MAX_PLAYERS", "10"),
        var(env, "SERVER_PORT", "19132"),
    );

    files
        .text("server.properties", properties)
        .text("allowlist.json", "[]\n")
        .text("permissions.json", "[]\n")
        .text("valid_known_packs.json", "[{\"file_version\":2}]\n")
        .text(&format!("worlds/{level}/levelname.txt"), level.clone())
        .data(&format!("worlds/{level}/level.dat"), 2_430)
        .text(&format!("worlds/{level}/db/CURRENT"), "MANIFEST-000005\n")
        .data(&format!("worlds/{level}/db/MANIFEST-000005"), 512)
        .data(&format!("worlds/{level}/db/000004.ldb"), 16_384)
        .dir("behavior_packs/")
        .dir("resource_packs/");
}

fn valheim_files(files: &mut Files, env: &Env) {
    let world = var(env, "WORLD_NAME", "Dedicated").to_owned();

    files
        .text("adminlist.txt", "// List admin players ID  ONE per line\n")
        .text("bannedlist.txt", "// List banned players ID  ONE per line\n")
        .text("permittedlist.txt", "// List permitted players ID ONE per line\n")
        .data(&format!("worlds_local/{world}.db"), 16_384)
        .data(&format!("worlds_local/{world}.fwl"), 212)
        .dir("backups/");
}

fn terraria_files(files: &mut Files, env: &Env) {
    let world = var(env, "TMOD_WORLDNAME", "World").to_owned();

    files
        .data(&format!("tModLoader/Worlds/{world}.wld"), 16_384)
        .data(&format!("tModLoader/Worlds/{world}.twld"), 1_024)
        .text("tModLoader/Mods/enabled.json", "[]\n")
        .dir("tModLoader/Players/")
        .text(
            "serverconfig.txt",
            format!(
                "world=/data/tModLoader/Worlds/{world}.wld\nautocreate={}\ndifficulty={}\nmaxplayers={}\nport=7777\nmotd={}\n",
                var(env, "TMOD_WORLDSIZE", "2"),
                var(env, "TMOD_DIFFICULTY", "0"),
                var(env, "TMOD_MAXPLAYERS", "8"),
                var(env, "TMOD_MOTD", "Welcome!"),
            ),
        );
}

fn palworld_files(files: &mut Files, env: &Env) {
    let settings = format!(
        "[/Script/Pal.PalGameWorldSettings]\nOptionSettings=(Difficulty=None,DayTimeSpeedRate=1.000000,NightTimeSpeedRate=1.000000,ExpRate=1.000000,ServerPlayerMaxNum={},ServerName=\"{}\",ServerDescription=\"{}\",PublicPort=8211,RCONEnabled=True,RCONPort=25575)\n",
        var(env, "PLAYERS", "16"),
        var(env, "SERVER_NAME", "Palworld server"),
        var(env, "SERVER_DESCRIPTION", ""),
    );
    let save = format!("Pal/Saved/SaveGames/0/{:016X}{:016X}", files.seed, splitmix(files.seed));

    files
        .text("Pal/Saved/Config/LinuxServer/PalWorldSettings.ini", settings)
        .data(&format!("{save}/Level.sav"), 16_384)
        .data(&format!("{save}/LevelMeta.sav"), 640)
        .data(&format!("{save}/WorldOption.sav"), 1_120)
        .dir(&format!("{save}/Players/"))
        .dir("backups/");
}

fn var<'a>(env: &'a Env, key: &str, default: &'a str) -> &'a str {
    env.get(key)
        .map(String::as_str)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(default)
}

fn version(env: &Env, latest: &str) -> String {
    match var(env, "VERSION", "LATEST") {
        version if version.eq_ignore_ascii_case("latest") => latest.to_owned(),
        version => version.to_owned(),
    }
}

fn seed_number(env: &Env) -> i64 {
    splitmix(hash(&format!("{env:?}"))) as i64
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars.flat_map(char::to_lowercase)).collect())
        .unwrap_or_default()
}

fn stamp(text: &str, at: i64) -> String {
    if !text.contains('{') {
        return text.to_owned();
    }

    let Ok(time) = Timestamp::from_millisecond(at) else {
        return text.to_owned();
    };
    let millis = at.rem_euclid(1000);

    text.replace("{time}", &time.strftime("%H:%M:%S").to_string())
        .replace(
            "{datetime}",
            &format!("{}:{millis:03}", time.strftime("%Y-%m-%d %H:%M:%S")),
        )
        .replace("{syslog}", &time.strftime("%b %d %H:%M:%S").to_string())
        .replace("{usdate}", &time.strftime("%m/%d/%Y %H:%M:%S").to_string())
}

/// FNV-1a, so every process derives the same numbers from the same name.
pub fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub fn splitmix(mut state: u64) -> u64 {
    state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut mixed = state;
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}
