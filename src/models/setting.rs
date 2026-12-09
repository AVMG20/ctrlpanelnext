use laravel::model::{create, model};
use laravel::time::Timestamp;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A group of settings stored as one JSON document under `KEY`. Fields missing from the stored
/// document fall back to `Default`, so mark the struct `#[serde(default)]`.
pub trait SettingGroup: Serialize + DeserializeOwned + Default {
    const KEY: &'static str;
}

#[model]
pub struct Setting {
    pub id: u64,
    pub key: String,
    pub value: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Setting {
    /// Reads a settings group, or its defaults when it was never saved.
    pub async fn get<T: SettingGroup>() -> laravel::Result<T> {
        match Setting::first_where(Setting::key.eq(T::KEY)).await? {
            Some(setting) => Ok(serde_json::from_value(setting.value)?),
            None => Ok(T::default()),
        }
    }

    pub async fn put<T: SettingGroup>(group: &T) -> laravel::Result<()> {
        let value = serde_json::to_value(group)?;

        Setting::update_or_create(Setting::key.eq(T::KEY), create!(Setting { value, .. })).await?;

        Ok(())
    }
}
