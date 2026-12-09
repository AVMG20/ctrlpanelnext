use app::store::html::{sanitize, sanitize_optional};

#[laravel::test]
fn formatting_survives() {
    let html = "<h2 class=\"text-center\">Title</h2><p>Some <strong>bold</strong>, <em>italic</em>, <u>underlined</u>, \
                <s>struck</s> and <code>code</code>.</p><ul><li>One</li></ul><ol><li>Two</li></ol>\
                <blockquote><p>Quote</p></blockquote><hr><p>Line<br>break</p>";

    assert_eq!(sanitize(html), html);
}

#[laravel::test]
fn scripts_and_styles_are_removed() {
    assert_eq!(sanitize("<p>Hi</p><script>alert(1)</script>"), "<p>Hi</p>");
    assert_eq!(sanitize("<style>body{display:none}</style><p>Hi</p>"), "<p>Hi</p>");
    assert_eq!(sanitize("<iframe src=\"https://evil.test\"></iframe>"), "");
    assert_eq!(sanitize("<svg><script>alert(1)</script></svg>"), "");
}

#[laravel::test]
fn event_handlers_and_inline_styles_are_removed() {
    assert_eq!(
        sanitize("<p onclick=\"alert(1)\" style=\"color:red\" class=\"evil text-right\">Hi</p>"),
        "<p class=\"text-right\">Hi</p>"
    );
    assert_eq!(
        sanitize("<img src=\"https://cdn.test/a.png\" onerror=\"alert(1)\">"),
        "<img src=\"https://cdn.test/a.png\">"
    );
}

#[laravel::test]
fn only_safe_link_and_image_urls_are_kept() {
    assert_eq!(
        sanitize("<a href=\"javascript:alert(1)\">x</a>"),
        "<a rel=\"noopener noreferrer\">x</a>"
    );
    assert_eq!(
        sanitize("<a href=\"https://example.com\" target=\"_blank\">x</a>"),
        "<a href=\"https://example.com\" target=\"_blank\" rel=\"noopener noreferrer\">x</a>"
    );
    assert_eq!(
        sanitize("<a href=\"/store\" target=\"_top\">x</a>"),
        "<a href=\"/store\" rel=\"noopener noreferrer\">x</a>"
    );
    assert_eq!(sanitize("<img src=\"data:image/png;base64,AAAA\">"), "<img>");
    assert_eq!(sanitize("<img src=\"javascript:alert(1)\">"), "<img>");
    assert_eq!(
        sanitize("<img src=\"/storage/a.png\" alt=\"A\">"),
        "<img src=\"/storage/a.png\" alt=\"A\">"
    );
}

#[laravel::test]
fn empty_documents_are_stored_as_nothing() {
    assert_eq!(sanitize_optional(None), None);
    assert_eq!(sanitize_optional(Some("<p></p>".into())), None);
    assert_eq!(sanitize_optional(Some("<p> <br> </p>".into())), None);
    assert_eq!(sanitize_optional(Some("<script>x</script>".into())), None);
    assert_eq!(sanitize_optional(Some("<p>Hi</p>".into())), Some("<p>Hi</p>".into()));
    assert_eq!(sanitize_optional(Some("<hr>".into())), Some("<hr>".into()));
}
