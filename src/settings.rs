//! Typed settings groups, each stored as one JSON document in the `settings` table. Read one with
//! `Setting::get::<Branding>()` and save it with `Setting::put(&branding)`.

use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::billing::Credits;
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Billing {
    /// How long a server keeps running after its owner's balance can't cover it.
    pub grace_period_hours: u32,
    /// How long a suspended server is kept before it's deleted.
    pub delete_after_suspended_days: u32,
    /// Customers are warned once their balance drops below this.
    pub low_balance_threshold: Credits,
}

impl Default for Billing {
    fn default() -> Self {
        Self {
            grace_period_hours: 24,
            delete_after_suspended_days: 7,
            low_balance_threshold: Credits::from_credits(5),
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
