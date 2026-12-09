//! Typed settings groups, each stored as one JSON document in the `settings` table. Read one with
//! `Setting::get::<Branding>()` and save it with `Setting::put(&branding)`.

use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::SettingGroup;

/// The store's identity, shared with every page as the `branding` prop.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Branding {
    pub store_name: String,
    /// Paths on the `public` disk.
    pub logo_path: Option<String>,
    pub icon_path: Option<String>,
    pub favicon_path: Option<String>,
    pub theme: ThemePreset,
}

impl Default for Branding {
    fn default() -> Self {
        Self {
            store_name: "CtrlPanel".into(),
            logo_path: None,
            icon_path: None,
            favicon_path: None,
            theme: ThemePreset::Violet,
        }
    }
}

impl SettingGroup for Branding {
    const KEY: &'static str = "branding";
}

/// The theme presets in `resources/css/app.css`, applied as `data-theme` on `<html>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreset {
    #[default]
    Violet,
    Emerald,
    Crimson,
    Amber,
    Ocean,
}

/// Admin-authored HTML shown on every storefront page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoreContent {
    pub header_html: Option<String>,
    pub footer_html: Option<String>,
}

impl SettingGroup for StoreContent {
    const KEY: &'static str = "store";
}

/// The hourly billing rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Billing {
    /// How many days a server suspended for unpaid credits is kept before it's terminated.
    pub grace_period_days: u32,
    /// Customers are warned once their balance covers fewer than this many hours of their
    /// servers.
    pub low_balance_warning_hours: u32,
    /// How many hours of a new server's cost a customer must hold beyond its setup fee and first
    /// hour before they may buy it.
    pub minimum_balance_hours: u32,
}

impl Default for Billing {
    fn default() -> Self {
        Self {
            grace_period_days: 7,
            low_balance_warning_hours: 24,
            minimum_balance_hours: 0,
        }
    }
}

impl SettingGroup for Billing {
    const KEY: &'static str = "billing";
}

/// Where game servers are reachable, and the host ports they may be given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Network {
    /// The address allocations bind to on the host.
    pub bind_ip: String,
    /// The address or hostname customers connect to.
    pub public_host: String,
    pub port_range_start: u16,
    pub port_range_end: u16,
}

impl Default for Network {
    fn default() -> Self {
        Self {
            bind_ip: "0.0.0.0".into(),
            public_host: "127.0.0.1".into(),
            port_range_start: 25_565,
            port_range_end: 25_665,
        }
    }
}

impl SettingGroup for Network {
    const KEY: &'static str = "network";
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Docker {
    pub socket: String,
    /// The Docker network every game container joins.
    pub network: String,
    /// The host directory holding each server's data volume.
    pub data_path: String,
    pub backups_path: String,
}

impl Default for Docker {
    fn default() -> Self {
        Self {
            socket: "unix:///var/run/docker.sock".into(),
            network: "ctrlpanel".into(),
            data_path: "storage/app/servers".into(),
            backups_path: "storage/app/backups".into(),
        }
    }
}

impl SettingGroup for Docker {
    const KEY: &'static str = "docker";
}
