use laravel::head::{self, Head};
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde::Serialize;

use crate::http::handlers::store::public_url;
use crate::models::{AdminPolicy, Category};
use crate::store::{html, images};

#[laravel::input(fills = Category)]
pub struct CategoryForm {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(
        required,
        max_length(255),
        regex(r"\A[a-z0-9]+(-[a-z0-9]+)*\z").message("The slug may only contain letters, numbers, and dashes."),
    )]
    pub slug: String,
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
    #[fill(skip)]
    #[validate(image, max_kilobytes(2048))]
    pub image: Option<UploadedFile>,
    #[fill(skip)]
    #[serde(default)]
    pub remove_image: bool,
}

impl ValidatesRequest for CategoryForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.can(AdminPolicy::access, ()).await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let mut unique = Rule::unique(Category::slug);
        if request.route("category").is_some() {
            unique = unique.ignore(request.model::<Category>("category").await?.id);
        }

        Ok(rules.field("slug", [unique]))
    }
}

impl CategoryForm {
    fn sanitized(mut self) -> Self {
        self.content_before = html::sanitize_optional(self.content_before.take());
        self.content_after = html::sanitize_optional(self.content_after.take());
        self
    }
}

pub async fn index() -> laravel::Result<Page> {
    let categories = Category::query()
        .with_count(Category::products)
        .order_by(Category::sort_order)
        .order_by(Category::id)
        .get()
        .await?;

    let mut rows = Vec::with_capacity(categories.len());
    for category in &categories {
        rows.push(CategoryRow::new(category).await?);
    }

    Ok(inertia::render("Admin/Categories/Index", props! { categories => rows }))
}

pub async fn create() -> Page {
    head::merge(Head::new().title("New category"));

    inertia::render("Admin/Categories/Form", props! { category => None::<CategoryRow> })
}

pub async fn store(Valid(form): Valid<CategoryForm>) -> laravel::Result<Redirect> {
    let mut form = form.sanitized();
    let image_path = images::replace(None, form.image.take(), false, "categories").await?;
    let last: Option<i32> = Category::query().max(Category::sort_order).await?;
    let sort_order = last.map_or(0, |last| last + 1);

    let category = create!(Category {
        image_path,
        sort_order,
        ..form
    })
    .await?;

    inertia::flash("success", format!("{} was created.", category.name))?;

    Ok(redirect!(index))
}

pub async fn edit(mut category: Category) -> laravel::Result<Page> {
    category.load_count(Category::products).await?;

    head::merge(Head::new().title(format!("Edit {}", category.name)));

    Ok(inertia::render(
        "Admin/Categories/Form",
        props! {
            category => CategoryRow::new(&category).await?,
            draft => category.draft.clone(),
            draft_saved_at => category.draft_saved_at,
        },
    ))
}

pub async fn update(mut category: Category, Valid(form): Valid<CategoryForm>) -> laravel::Result<Redirect> {
    let mut form = form.sanitized();
    let image_path = images::replace(
        category.image_path.clone(),
        form.image.take(),
        form.remove_image,
        "categories",
    )
    .await?;

    update!(category {
        image_path,
        draft: None,
        draft_saved_at: None,
        ..form
    })
    .await?;

    inertia::flash("success", format!("{} was saved.", category.name))?;

    Ok(redirect!(index))
}

pub async fn destroy(category: Category) -> laravel::Result<Redirect> {
    if category.products().exists().await? {
        inertia::flash("error", "Move or delete this category's products before deleting it.")?;

        return Ok(Redirect::back());
    }

    let name = category.name.clone();
    let image_path = category.image_path.clone();
    category.delete().await?;
    images::delete(image_path.as_deref()).await?;

    inertia::flash("success", format!("{name} was deleted."))?;

    Ok(redirect!(index))
}

/// A category as the admin's list and form show it.
#[derive(Serialize)]
pub struct CategoryRow {
    id: u64,
    name: String,
    slug: String,
    description: Option<String>,
    icon: Option<String>,
    image_url: Option<String>,
    is_visible: bool,
    sort_order: i32,
    content_before: Option<String>,
    content_after: Option<String>,
    products_count: u64,
}

impl CategoryRow {
    async fn new(category: &Category) -> laravel::Result<Self> {
        Ok(Self {
            id: category.id,
            name: category.name.clone(),
            slug: category.slug.clone(),
            description: category.description.clone(),
            icon: category.icon.clone(),
            image_url: public_url(category.image_path.as_deref()).await?,
            is_visible: category.is_visible,
            sort_order: category.sort_order,
            content_before: category.content_before.clone(),
            content_after: category.content_after.clone(),
            products_count: category.products.count(),
        })
    }
}
