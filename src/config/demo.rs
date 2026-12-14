use laravel::config::Section;

/// The accounts a public demo hands out on its login page. They log in with `password`.
pub const ACCOUNTS: [&str; 2] = ["admin@example.com", "demo@example.com"];

/// Demo mode (`APP_DEMO=true`): a public demo on a host without Docker. Servers run on the
/// simulated engine (`runtime::simulator`), the demo seed adds customers and servers, the login
/// page offers one-click sign-in, the demo accounts can't be taken over, and `demo:reset` puts
/// everything back daily.
#[derive(Clone, Debug, Section)]
pub struct Demo {
    #[env("APP_DEMO", default = false)]
    pub enabled: bool,
}

impl Demo {
    pub fn is_on() -> bool {
        laravel::config().section::<Self>().enabled
    }

    /// Whether demo mode keeps this account's sign-in details and role as they are.
    pub fn protects(email: &str) -> bool {
        Self::is_on()
            && ACCOUNTS
                .iter()
                .any(|account| account.eq_ignore_ascii_case(email.trim()))
    }
}
