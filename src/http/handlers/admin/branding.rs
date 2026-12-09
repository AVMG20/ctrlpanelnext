use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::store::public_url;
use crate::models::{AdminPolicy, Setting};
use crate::settings::{Branding, ThemePreset};
use crate::store::images;

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct BrandingForm {
    #[validate(required, max_length(64))]
    pub store_name: String,
    pub theme: ThemePreset,
    #[validate(image, max_kilobytes(2048))]
    pub logo: Option<UploadedFile>,
    #[validate(image, max_kilobytes(1024))]
    pub icon: Option<UploadedFile>,
    #[validate(image, max_kilobytes(512))]
    pub favicon: Option<UploadedFile>,
    #[serde(default)]
    pub remove_logo: bool,
    #[serde(default)]
    pub remove_icon: bool,
    #[serde(default)]
    pub remove_favicon: bool,
}

pub async fn edit() -> laravel::Result<Page> {
    let branding = Setting::get::<Branding>().await?;

    Ok(inertia::render(
        "Admin/Settings/Branding",
        props! {
            branding => BrandingDetails {
                logo_url: public_url(branding.logo_path.as_deref()).await?,
                icon_url: public_url(branding.icon_path.as_deref()).await?,
                favicon_url: public_url(branding.favicon_path.as_deref()).await?,
                store_name: branding.store_name,
                theme: branding.theme,
            },
        },
    ))
}

pub async fn update(Valid(form): Valid<BrandingForm>) -> laravel::Result<Redirect> {
    let current = Setting::get::<Branding>().await?;

    let branding = Branding {
        logo_path: images::replace(current.logo_path, form.logo, form.remove_logo, "branding").await?,
        icon_path: images::replace(current.icon_path, form.icon, form.remove_icon, "branding").await?,
        favicon_path: images::replace(current.favicon_path, form.favicon, form.remove_favicon, "branding").await?,
        store_name: form.store_name,
        theme: form.theme,
    };
    Setting::put(&branding).await?;

    inertia::flash("success", "Branding was saved.")?;

    Ok(Redirect::back())
}

#[derive(Serialize)]
struct BrandingDetails {
    store_name: String,
    theme: ThemePreset,
    logo_url: Option<String>,
    icon_url: Option<String>,
    favicon_url: Option<String>,
}
