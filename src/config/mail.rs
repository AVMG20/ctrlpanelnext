use laravel::config::Section;

/// The `smtp` mailer's server, which `MAIL_MAILER=smtp` selects.
#[derive(Clone, Section)]
pub struct Smtp {
    #[env("MAIL_HOST", default = "127.0.0.1")]
    pub host: String,
    #[env("MAIL_PORT", default = 1025)]
    pub port: u16,
    #[env("MAIL_USERNAME")]
    pub username: Option<String>,
    #[env("MAIL_PASSWORD")]
    pub password: Option<String>,
    /// `tls` for implicit TLS (usually port 465), `starttls` (usually 587), or `none` for a local
    /// catcher such as Mailpit.
    #[env("MAIL_ENCRYPTION", default = "none")]
    pub encryption: String,
}
