//! Admin-authored rich text. The admin editor writes HTML, and everything stored from it goes
//! through [`sanitize`] first, so the storefront may render it as-is without running scripts.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use ammonia::{Builder, UrlRelative};

const TAGS: &[&str] = &[
    "h1",
    "h2",
    "h3",
    "h4",
    "p",
    "br",
    "hr",
    "ul",
    "ol",
    "li",
    "blockquote",
    "pre",
    "code",
    "strong",
    "b",
    "em",
    "i",
    "u",
    "s",
    "del",
    "a",
    "img",
];

const ALIGNABLE: &[&str] = &["p", "h1", "h2", "h3", "h4"];

const ALIGNMENTS: &[&str] = &["text-left", "text-center", "text-right", "text-justify"];

static SANITIZER: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut builder = Builder::empty();

    builder
        .tags(TAGS.iter().copied().collect())
        .tag_attributes(HashMap::from([
            ("a", HashSet::from(["href", "target"])),
            ("img", HashSet::from(["src", "alt", "title"])),
        ]))
        .allowed_classes(
            ALIGNABLE
                .iter()
                .map(|tag| (*tag, ALIGNMENTS.iter().copied().collect()))
                .collect(),
        )
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .url_relative(UrlRelative::PassThrough)
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            ("a", "target") => (value == "_blank").then_some(value.into()),
            ("img", "src") => is_web_image(value).then_some(value.into()),
            _ => Some(value.into()),
        })
        .strip_comments(true);

    builder
});

/// Strips everything but simple formatting from admin-authored HTML: no scripts, styles, event
/// handlers, or `javascript:` URLs survive.
pub fn sanitize(html: &str) -> String {
    SANITIZER.clean(html).to_string()
}

/// Sanitizes optional rich text, treating an editor's empty document (`<p></p>`) as no content.
pub fn sanitize_optional(html: Option<String>) -> Option<String> {
    let clean = sanitize(html.as_deref()?);

    has_content(&clean).then_some(clean)
}

fn has_content(html: &str) -> bool {
    html.contains("<img") || html.contains("<hr") || has_text(html)
}

fn has_text(html: &str) -> bool {
    let mut in_tag = false;

    html.chars().any(|character| match character {
        '<' => {
            in_tag = true;
            false
        }
        '>' => {
            in_tag = false;
            false
        }
        _ => !in_tag && !character.is_whitespace(),
    })
}

/// Images may come from the store itself or any `http(s)` host, but never `data:` or other schemes.
fn is_web_image(src: &str) -> bool {
    let src = src.trim().to_ascii_lowercase();

    src.starts_with("https://") || src.starts_with("http://") || (src.starts_with('/') && !src.starts_with("//"))
}
