use laravel::db;
use laravel::inertia;
use laravel::model::{create, joined};
use laravel::prelude::*;

use crate::http::handlers::admin::products;
use crate::models::{AddonOffer, Product, ProductOption, ProductOptionValue};

/// Duplicates a product with its options, option values, and addon terms. The copy starts hidden
/// so it can be adjusted before customers see it, and leaves the original's unpublished draft behind.
pub async fn store(product: Product) -> laravel::Result<Redirect> {
    let copy = db::transaction(async |_| {
        let copy = create!(Product {
            name: format!("{} (copy)", product.name),
            slug: free_slug(&product.slug).await?,
            is_visible: false,
            is_featured: false,
            ..product.replicate().except((Product::draft, Product::draft_saved_at))
        })
        .await?;

        let options = product.options().with(ProductOption::values).get().await?;
        for option in &options {
            let option_copy = create!(ProductOption {
                product_id: copy.id,
                ..option.replicate()
            })
            .await?;

            for value in option.values.iter() {
                create!(ProductOptionValue {
                    product_option_id: option_copy.id,
                    ..value.replicate()
                })
                .await?;
            }
        }

        let offers = product
            .addons()
            .joined()
            .get()
            .await?
            .iter()
            .map(|addon| {
                (
                    addon.id,
                    joined!(AddonOffer {
                        display: addon.join.display,
                        max_quantity: addon.join.max_quantity,
                        price_per_month: addon.join.price_per_month,
                    }),
                )
            })
            .collect::<Vec<_>>();
        copy.addons().sync(offers).await?;

        Ok(copy)
    })
    .await?;

    inertia::flash(
        "success",
        format!(
            "Copied {}. The copy stays hidden until you make it visible.",
            product.name
        ),
    )?;

    Ok(redirect!(products::edit, &copy))
}

/// The first of `<slug>-copy`, `<slug>-copy-2`, ... that no product uses yet.
async fn free_slug(slug: &str) -> laravel::Result<String> {
    let mut candidate = format!("{slug}-copy");
    let mut attempt = 1;

    while Product::query().filter(Product::slug.eq(&candidate)).exists().await? {
        attempt += 1;
        candidate = format!("{slug}-copy-{attempt}");
    }

    Ok(candidate)
}
