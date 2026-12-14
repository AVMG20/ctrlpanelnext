use laravel::inertia::{self, Page};
use laravel::model::{Joined, update};
use laravel::prelude::*;

use crate::http::handlers::admin::DraftSaved;
use crate::http::handlers::store::{DraftPreview, products as storefront};
use crate::models::{Addon, OfferedAddon, Product, ProductDraft, ProductOption};
use crate::store::{Offer, Selection};

/// The product's order page with its draft applied. Only admins get here, and customers keep
/// seeing the published page.
pub async fn show(product: Product, Query(selection): Query<Selection>) -> laravel::Result<Page> {
    let draft_preview = DraftPreview {
        edit_url: format!("/admin/products/{}/edit", product.id),
    };
    let draft = product.draft.clone();

    let mut options = ProductOption::for_product(&product).await?;
    if let Some(draft) = &draft {
        draft.apply_options(&mut options);
    }
    let mut offer = Offer::with_options(product.with_draft_applied(), options).await?;
    if let Some(draft) = draft {
        offer.addons = drafted_addons(&draft).await?;
    }
    let category = offer.category.clone();

    storefront::page(offer, category, &selection, Some(draft_preview)).await
}

/// Autosaves the edit form without publishing anything.
pub async fn update(mut product: Product, Valid(form): Valid<ProductDraft>) -> laravel::Result<Json<DraftSaved>> {
    let draft = Some(form);
    update!(product {
        draft,
        draft_saved_at: laravel::now(),
    })
    .await?;

    Ok(Json(DraftSaved {
        saved_at: product.draft_saved_at,
    }))
}

pub async fn destroy(mut product: Product) -> laravel::Result<Redirect> {
    update!(product {
        draft: None,
        draft_saved_at: None,
    })
    .await?;

    inertia::flash("success", "The draft was discarded.")?;

    Ok(Redirect::back())
}

/// The active addons the draft offers, on the draft's terms, in display order.
async fn drafted_addons(draft: &ProductDraft) -> laravel::Result<Vec<OfferedAddon>> {
    let ids: Vec<u64> = draft.addons.iter().map(|terms| terms.addon_id).collect();
    let addons = Addon::query()
        .filter(Addon::id.is_in(&ids) & Addon::is_active.eq(true))
        .order_by(Addon::sort_order)
        .order_by(Addon::id)
        .get()
        .await?;

    Ok(addons
        .into_iter()
        .filter_map(|addon| {
            let terms = draft.addons.iter().find(|terms| terms.addon_id == addon.id)?;

            Some(Joined {
                join: terms.offer(),
                model: addon,
            })
        })
        .collect())
}
