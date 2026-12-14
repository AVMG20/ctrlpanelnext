//! The demo store's catalog: popular games on well-maintained community images, three tiers each.
//! Prices are in thousandths of a credit per month (`4_000` is 4 credits).

use super::catalog::{AddonSeed, CategorySeed, Game, OfferSeed, OptionSeed, Tier};
use crate::models::{AddonDisplay, AddonResource};

pub const ADDONS: &[AddonSeed] = &[
    AddonSeed {
        slug: "extra-backup-slot",
        name: "Extra backup slot",
        description: "Keep one more backup of your world.",
        resource: AddonResource::Backups,
        amount: 1,
        price: 500,
        max_quantity: 3,
    },
    AddonSeed {
        slug: "extra-port",
        name: "Extra port",
        description: "An additional port for plugins such as voice chat, web maps, or query.",
        resource: AddonResource::Ports,
        amount: 1,
        price: 750,
        max_quantity: 3,
    },
];

const BACKUP_SLOTS: OfferSeed = OfferSeed {
    slug: "extra-backup-slot",
    display: AddonDisplay::Quantity,
    max_quantity: None,
};

/// Only Minecraft: Java Edition plugins (voice chat, Dynmap, query) listen on ports of their own.
const EXTRA_PORTS: OfferSeed = OfferSeed {
    slug: "extra-port",
    display: AddonDisplay::Quantity,
    max_quantity: None,
};

pub const GAMES: &[Game] = &[MINECRAFT_JAVA, MINECRAFT_BEDROCK, VALHEIM, TERRARIA, PALWORLD];

const MINECRAFT_JAVA: Game = Game {
    template: "minecraft-java",
    category: CategorySeed {
        name: "Minecraft: Java Edition",
        slug: "minecraft",
        description: "Lag-free Java servers for survival worlds, plugin networks, and modpacks.",
        content_before: "<h2>Your world, always online</h2>\
            <p>Every plan runs on dedicated CPU time with NVMe storage and starts in under a minute. \
            Pick Paper for plugins, Fabric or Forge for mods, or plain vanilla, and switch any time.</p>\
            <ul><li>One-click server software and version switching</li>\
            <li>Automatic backups you can restore yourself</li>\
            <li>Full file access and a live console</li></ul>",
        content_after: "<h3>Not sure which plan to pick?</h3>\
            <p>Vanilla and light plugin servers for a few friends run well on <strong>Dirt</strong>. \
            Communities of 10 to 30 players or small modpacks fit <strong>Stone</strong>, and large modpacks \
            or busy networks want <strong>Diamond</strong>.</p>\
            <p>By ordering a Minecraft server you agree to the <a href=\"https://aka.ms/MinecraftEULA\">Minecraft EULA</a>.</p>",
    },
    tiers: &[
        Tier {
            name: "Dirt",
            slug: "minecraft-dirt",
            summary: "2 GB for vanilla or a handful of plugins with friends.",
            badge: None,
            memory_mb: 2048,
            cpu_percent: 100,
            disk_mb: 10_240,
            ports: 1,
            backups: 1,
            price: 4_000,
            featured: false,
        },
        Tier {
            name: "Stone",
            slug: "minecraft-stone",
            summary: "4 GB for growing communities and light modpacks.",
            badge: Some("Popular"),
            memory_mb: 4096,
            cpu_percent: 200,
            disk_mb: 25_600,
            ports: 2,
            backups: 3,
            price: 8_000,
            featured: true,
        },
        Tier {
            name: "Diamond",
            slug: "minecraft-diamond",
            summary: "8 GB for big modpacks and busy plugin servers.",
            badge: None,
            memory_mb: 8192,
            cpu_percent: 400,
            disk_mb: 51_200,
            ports: 3,
            backups: 5,
            price: 16_000,
            featured: false,
        },
    ],
    options: &[],
    addons: &[BACKUP_SLOTS, EXTRA_PORTS],
};

const MINECRAFT_BEDROCK: Game = Game {
    template: "minecraft-bedrock",
    category: CategorySeed {
        name: "Minecraft: Bedrock Edition",
        slug: "minecraft-bedrock",
        description: "Crossplay servers for Xbox, PlayStation, Switch, mobile, and Windows.",
        content_before: "<h2>Play together on any device</h2>\
            <p>Bedrock servers let friends join from consoles, phones, tablets, and Windows. \
            They're light on memory, so even the smallest plan handles a full group of friends.</p>",
        content_after: "<p>Joining from a console? Use a server list app or the Featured Servers workaround, \
            then connect with your server's address and port from the Network tab.</p>\
            <p>By ordering a Minecraft server you agree to the <a href=\"https://aka.ms/MinecraftEULA\">Minecraft EULA</a>.</p>",
    },
    tiers: &[
        Tier {
            name: "Pebble",
            slug: "bedrock-pebble",
            summary: "1 GB for a small group of friends.",
            badge: None,
            memory_mb: 1024,
            cpu_percent: 100,
            disk_mb: 5_120,
            ports: 1,
            backups: 1,
            price: 2_500,
            featured: false,
        },
        Tier {
            name: "Boulder",
            slug: "bedrock-boulder",
            summary: "2 GB for bigger worlds and up to 20 players.",
            badge: Some("Popular"),
            memory_mb: 2048,
            cpu_percent: 150,
            disk_mb: 10_240,
            ports: 1,
            backups: 2,
            price: 4_500,
            featured: false,
        },
        Tier {
            name: "Mountain",
            slug: "bedrock-mountain",
            summary: "4 GB for large add-on packs and busy realms.",
            badge: None,
            memory_mb: 4096,
            cpu_percent: 200,
            disk_mb: 20_480,
            ports: 2,
            backups: 4,
            price: 8_000,
            featured: false,
        },
    ],
    options: &[OptionSeed {
        env_key: "VERSION",
        is_offered: true,
        surcharges: &[],
    }],
    addons: &[BACKUP_SLOTS],
};

const VALHEIM: Game = Game {
    template: "valheim",
    category: CategorySeed {
        name: "Valheim",
        slug: "valheim",
        description: "Always-on Viking worlds for you and your clan.",
        content_before: "<h2>Raid together, even when the host is offline</h2>\
            <p>Keep your world running around the clock so your clan can play whenever they like. \
            Every plan includes the two UDP ports Valheim needs.</p>",
        content_after: "<p>Want mods? Turn on <strong>BepInEx mod support</strong> when you order, then drop plugins into the \
            <code>bepinex/plugins</code> folder from the Files tab.</p>",
    },
    tiers: &[
        Tier {
            name: "Viking",
            slug: "valheim-viking",
            summary: "4 GB for up to 5 players.",
            badge: None,
            memory_mb: 4096,
            cpu_percent: 200,
            disk_mb: 20_480,
            ports: 2,
            backups: 2,
            price: 7_000,
            featured: false,
        },
        Tier {
            name: "Jarl",
            slug: "valheim-jarl",
            summary: "6 GB for full 10-player servers.",
            badge: Some("Popular"),
            memory_mb: 6144,
            cpu_percent: 300,
            disk_mb: 30_720,
            ports: 2,
            backups: 4,
            price: 10_000,
            featured: true,
        },
        Tier {
            name: "Odin",
            slug: "valheim-odin",
            summary: "8 GB for heavily modded worlds.",
            badge: None,
            memory_mb: 8192,
            cpu_percent: 400,
            disk_mb: 40_960,
            ports: 2,
            backups: 6,
            price: 14_000,
            featured: false,
        },
    ],
    options: &[OptionSeed {
        env_key: "BEPINEX",
        is_offered: true,
        surcharges: &[("true", 500)],
    }],
    addons: &[BACKUP_SLOTS],
};

const TERRARIA: Game = Game {
    template: "terraria-tmodloader",
    category: CategorySeed {
        name: "Terraria",
        slug: "terraria",
        description: "Dig, build, and fight bosses with friends, vanilla or modded.",
        content_before: "<h2>Your own Terraria world, modded or not</h2>\
            <p>Every server runs tModLoader, so you can play vanilla today and add Calamity or Thorium tomorrow \
            by listing their Steam Workshop IDs.</p>",
        content_after: "<p>Large worlds and big mod packs need more memory. Start with <strong>Wizard</strong> for \
            popular modpacks like Calamity.</p>",
    },
    tiers: &[
        Tier {
            name: "Guide",
            slug: "terraria-guide",
            summary: "2 GB for vanilla worlds with friends.",
            badge: None,
            memory_mb: 2048,
            cpu_percent: 100,
            disk_mb: 10_240,
            ports: 1,
            backups: 1,
            price: 3_500,
            featured: false,
        },
        Tier {
            name: "Wizard",
            slug: "terraria-wizard",
            summary: "4 GB for popular modpacks like Calamity.",
            badge: Some("Popular"),
            memory_mb: 4096,
            cpu_percent: 200,
            disk_mb: 20_480,
            ports: 1,
            backups: 3,
            price: 6_000,
            featured: false,
        },
        Tier {
            name: "Moon Lord",
            slug: "terraria-moon-lord",
            summary: "6 GB for large worlds and huge mod lists.",
            badge: None,
            memory_mb: 6144,
            cpu_percent: 300,
            disk_mb: 30_720,
            ports: 2,
            backups: 5,
            price: 9_000,
            featured: false,
        },
    ],
    options: &[],
    addons: &[BACKUP_SLOTS],
};

const PALWORLD: Game = Game {
    template: "palworld",
    category: CategorySeed {
        name: "Palworld",
        slug: "palworld",
        description: "Catch, build, and survive together on a world that never sleeps.",
        content_before: "<h2>Built for Palworld's appetite</h2>\
            <p>Palworld is demanding, so every plan starts at 8 GB of memory with multithreading enabled \
            and fast storage for its frequent world saves.</p>",
        content_after: "<p>Planning a full 32-player server? Pick <strong>Jetragon</strong>.</p>",
    },
    tiers: &[
        Tier {
            name: "Lamball",
            slug: "palworld-lamball",
            summary: "8 GB for up to 8 players.",
            badge: None,
            memory_mb: 8192,
            cpu_percent: 300,
            disk_mb: 30_720,
            ports: 1,
            backups: 2,
            price: 12_000,
            featured: false,
        },
        Tier {
            name: "Cattiva",
            slug: "palworld-cattiva",
            summary: "12 GB for active groups of up to 16.",
            badge: Some("Popular"),
            memory_mb: 12_288,
            cpu_percent: 400,
            disk_mb: 40_960,
            ports: 2,
            backups: 4,
            price: 17_000,
            featured: true,
        },
        Tier {
            name: "Jetragon",
            slug: "palworld-jetragon",
            summary: "16 GB for full 32-player servers.",
            badge: None,
            memory_mb: 16_384,
            cpu_percent: 600,
            disk_mb: 61_440,
            ports: 2,
            backups: 6,
            price: 24_000,
            featured: false,
        },
    ],
    options: &[],
    addons: &[BACKUP_SLOTS],
};
