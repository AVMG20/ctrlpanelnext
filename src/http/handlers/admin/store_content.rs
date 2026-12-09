use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{AdminPolicy, Setting};
use crate::settings::StoreContent;
use crate::store::html;

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct StoreContentForm {
    #[validate(max_length(100_000), label = "header")]
    pub header_html: Option<String>,
    #[validate(max_length(100_000), label = "footer")]
    pub footer_html: Option<String>,
}

pub async fn edit() -> laravel::Result<Page> {
    Ok(inertia::render(
        "Admin/Settings/Store",
        props! { content => Setting::get::<StoreContent>().await? },
    ))
}

pub async fn update(Valid(form): Valid<StoreContentForm>) -> laravel::Result<Redirect> {
    Setting::put(&StoreContent {
        header_html: html::sanitize_optional(form.header_html),
        footer_html: html::sanitize_optional(form.footer_html),
    })
    .await?;

    inertia::flash("success", "Store content was saved.")?;

    Ok(Redirect::back())
}
