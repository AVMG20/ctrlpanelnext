use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{AdminPolicy, Category};

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct CategoryOrder {
    /// Every category's ID, in the order the storefront should list them.
    #[validate(required, max_items(500), distinct, each(exists(Category::id)))]
    pub ids: Vec<u64>,
}

pub async fn update(Valid(order): Valid<CategoryOrder>) -> laravel::Result<Redirect> {
    for (position, id) in order.ids.iter().enumerate() {
        let sort_order = i32::try_from(position).unwrap_or(i32::MAX);

        update!(Category::query().filter(Category::id.eq(*id)) { sort_order }).await?;
    }

    inertia::flash("success", "The category order was saved.")?;

    Ok(Redirect::back())
}
