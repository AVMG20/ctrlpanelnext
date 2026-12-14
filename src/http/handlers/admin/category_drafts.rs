use laravel::inertia::{self, Page};
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::admin::DraftSaved;
use crate::http::handlers::store::{DraftPreview, categories as storefront};
use crate::models::{Category, CategoryDraft};
use crate::store::html;

/// The category's storefront page with its draft applied. Only admins get here, and customers
/// keep seeing the published page.
pub async fn show(category: Category) -> laravel::Result<Page> {
    let draft_preview = DraftPreview {
        edit_url: format!("/admin/categories/{}/edit", category.id),
    };

    storefront::page(category.with_draft_applied(), Some(draft_preview)).await
}

/// Autosaves the edit form without publishing anything.
pub async fn update(
    mut category: Category,
    Valid(mut form): Valid<CategoryDraft>,
) -> laravel::Result<Json<DraftSaved>> {
    form.content_before = html::sanitize_optional(form.content_before.take());
    form.content_after = html::sanitize_optional(form.content_after.take());

    let draft = Some(form);
    update!(category {
        draft,
        draft_saved_at: laravel::now(),
    })
    .await?;

    Ok(Json(DraftSaved {
        saved_at: category.draft_saved_at,
    }))
}

pub async fn destroy(mut category: Category) -> laravel::Result<Redirect> {
    update!(category {
        draft: None,
        draft_saved_at: None,
    })
    .await?;

    inertia::flash("success", "The draft was discarded.")?;

    Ok(Redirect::back())
}
