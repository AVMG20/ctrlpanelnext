use laravel::db;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{AdminPolicy, Product};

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
    /// Unpublished edits from the admin form. Customers only ever see the columns above.
    #[serde(skip_serializing)]
    pub draft: Option<CategoryDraft>,
    pub draft_saved_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub products: HasMany<Product>,
}

impl Category {
    /// The category as publishing its draft would show it, for the admin's preview. The slug stays,
    /// so the preview's links keep working.
    pub fn with_draft_applied(mut self) -> Self {
        let Some(draft) = self.draft.take() else {
            return self;
        };

        if let Some(name) = draft.name.filter(|name| !name.trim().is_empty()) {
            self.name = name;
        }
        if draft.remove_image {
            self.image_path = None;
        }
        self.description = draft.description;
        self.icon = draft.icon;
        self.is_visible = draft.is_visible;
        self.content_before = draft.content_before;
        self.content_after = draft.content_after;

        self
    }
}

/// The category form as the admin left it, autosaved while they edit. A work in progress, so it
/// only checks types and lengths; saving the form validates it in full and publishes it.
#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
#[derive(Clone, Debug, PartialEq, Serialize, db::Json)]
pub struct CategoryDraft {
    #[validate(max_length(255))]
    pub name: Option<String>,
    #[transform(lowercase)]
    #[validate(max_length(255))]
    pub slug: Option<String>,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    #[validate(
        max_length(255),
        regex(r"\A(?:[a-z0-9-]+|/images/[A-Za-z0-9_/-]+\.(?:webp|png|svg))\z")
    )]
    pub icon: Option<String>,
    #[serde(default)]
    pub is_visible: bool,
    #[validate(max_length(100_000))]
    pub content_before: Option<String>,
    #[validate(max_length(100_000))]
    pub content_after: Option<String>,
    #[serde(default)]
    pub remove_image: bool,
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
