use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Product;

#[model]
pub struct Category {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    /// A Lucide icon name, or the path of a small square image bundled in `public/`.
    pub icon: Option<String>,
    /// A 16:9 banner: an upload on the `public` disk, or a path bundled in `public/`.
    pub image_path: Option<String>,
    #[default]
    pub sort_order: i32,
    #[default]
    pub is_visible: bool,
    /// Admin-authored HTML shown above the category's product cards.
    pub content_before: Option<String>,
    /// Admin-authored HTML shown below the category's product cards.
    pub content_after: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub products: HasMany<Product>,
}

#[factory(Category)]
pub struct CategoryFactory;

impl CategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Category> {
        create!(Category {
            name: fake.words(2),
            slug: fake.unique().slug(),
            description: fake.sentence(),
        })
    }

    pub fn hidden(self) -> Self {
        self.state(|category, _| category.is_visible(false))
    }
}
