//! Billing notices, each sent by email and to the dashboard bell.

use laravel::mail::Mailable;
use laravel::notification;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;

use crate::billing::Credits;
use crate::models::{NotificationLevel, User};
use crate::notifications::{Database, DatabaseMessage};

/// The one email layout every billing notice shares: a heading, a few short lines, an optional
/// highlighted fact, and a button.
#[derive(Mailable, Serialize)]
#[mail(subject = "{subject}", view = "mail.billing")]
pub struct BillingMail {
    pub subject: String,
    pub store_name: String,
    pub heading: String,
    pub lines: Vec<String>,
    pub highlight: Option<String>,
    pub action_label: String,
    pub action_url: String,
}

impl BillingMail {
    fn new(store_name: &str, subject: impl Into<String>, heading: impl Into<String>) -> Self {
        Self {
            subject: subject.into(),
            store_name: store_name.to_owned(),
            heading: heading.into(),
            lines: Vec::new(),
            highlight: None,
            action_label: "Open billing".into(),
            action_url: url::to("/billing"),
        }
    }

    fn line(mut self, line: impl Into<String>) -> Self {
        self.lines.push(line.into());
        self
    }

    fn highlight(mut self, highlight: impl Into<String>) -> Self {
        self.highlight = Some(highlight.into());
        self
    }
}

/// The customer's balance covers only a few more hours of their servers.
pub struct LowBalanceWarning {
    pub store_name: String,
    pub balance: Credits,
    pub hours_left: i64,
}

#[notification]
impl LowBalanceWarning {
    fn mail(&self, user: &User) -> BillingMail {
        BillingMail::new(&self.store_name, "Your credits are running low", "Your credits are running low")
            .line(format!("Hi {},", user.name))
            .line(format!(
                "At your servers' current usage, your balance lasts about {}. When it runs out, your servers are suspended until you add credits.",
                hours(self.hours_left)
            ))
            .highlight(format!("Balance: {} credits", self.balance))
    }

    #[via(Database)]
    fn database(&self, _user: &User) -> DatabaseMessage {
        DatabaseMessage::new("low_balance", "Your credits are running low")
            .level(NotificationLevel::Warning)
            .body(format!(
                "{} credits left, enough for about {}.",
                self.balance,
                hours(self.hours_left)
            ))
            .url("/billing")
    }
}

/// A server was suspended because the balance couldn't pay its next hour.
pub struct ServerSuspendedNotice {
    pub store_name: String,
    pub server_name: String,
    pub terminates_at: Timestamp,
}

#[notification]
impl ServerSuspendedNotice {
    fn mail(&self, user: &User) -> BillingMail {
        BillingMail::new(
            &self.store_name,
            format!("{} was suspended", self.server_name),
            format!("{} was suspended", self.server_name),
        )
        .line(format!("Hi {},", user.name))
        .line("Your balance couldn't cover the next hour of this server, so we stopped it. Add credits and it starts billing again right away; the suspended time is never charged.")
        .highlight(format!("Deleted on {} unless you add credits", date(self.terminates_at)))
    }

    #[via(Database)]
    fn database(&self, _user: &User) -> DatabaseMessage {
        DatabaseMessage::new("server_suspended", format!("{} was suspended", self.server_name))
            .level(NotificationLevel::Danger)
            .body(format!(
                "Out of credits. Add credits before {} to keep it.",
                date(self.terminates_at)
            ))
            .url("/billing")
    }
}

/// A suspended server is about to be terminated at the end of its grace period.
pub struct TerminationWarning {
    pub store_name: String,
    pub server_name: String,
    pub terminates_at: Timestamp,
}

#[notification]
impl TerminationWarning {
    fn mail(&self, user: &User) -> BillingMail {
        BillingMail::new(
            &self.store_name,
            format!("{} will be deleted soon", self.server_name),
            format!("{} will be deleted soon", self.server_name),
        )
        .line(format!("Hi {},", user.name))
        .line("This server is still suspended for unpaid credits. When its grace period ends, the server and its files are deleted for good.")
        .highlight(format!("Deleted on {}", date(self.terminates_at)))
    }

    #[via(Database)]
    fn database(&self, _user: &User) -> DatabaseMessage {
        DatabaseMessage::new(
            "server_termination_warning",
            format!("{} will be deleted soon", self.server_name),
        )
        .level(NotificationLevel::Danger)
        .body(format!("Add credits before {} to keep it.", date(self.terminates_at)))
        .url("/billing")
    }
}

/// A suspended server outlasted its grace period and was terminated.
pub struct ServerTerminatedNotice {
    pub store_name: String,
    pub server_name: String,
}

#[notification]
impl ServerTerminatedNotice {
    fn mail(&self, user: &User) -> BillingMail {
        BillingMail::new(
            &self.store_name,
            format!("{} was deleted", self.server_name),
            format!("{} was deleted", self.server_name),
        )
        .line(format!("Hi {},", user.name))
        .line("This server stayed suspended for unpaid credits past its grace period, so it was deleted. You can order a new one from the store at any time.")
    }

    #[via(Database)]
    fn database(&self, _user: &User) -> DatabaseMessage {
        DatabaseMessage::new("server_terminated", format!("{} was deleted", self.server_name))
            .level(NotificationLevel::Danger)
            .body("Its grace period ended while it was suspended for unpaid credits.")
            .url("/billing")
    }
}

/// An admin added credits to, or took them from, the customer's balance.
pub struct CreditsAdjusted {
    pub store_name: String,
    pub amount: Credits,
    pub balance: Credits,
    pub reason: String,
}

#[notification]
impl CreditsAdjusted {
    fn mail(&self, user: &User) -> BillingMail {
        BillingMail::new(&self.store_name, self.title(), self.title())
            .line(format!("Hi {},", user.name))
            .line(format!("Reason: {}", self.reason))
            .highlight(format!("New balance: {} credits", self.balance))
    }

    #[via(Database)]
    fn database(&self, _user: &User) -> DatabaseMessage {
        let level = if self.amount.is_negative() {
            NotificationLevel::Info
        } else {
            NotificationLevel::Success
        };

        DatabaseMessage::new("credits_adjusted", self.title())
            .level(level)
            .body(self.reason.clone())
            .url("/billing")
    }
}

impl CreditsAdjusted {
    fn title(&self) -> String {
        if self.amount.is_negative() {
            format!("{} credits were deducted from your balance", -self.amount)
        } else {
            format!("{} credits were added to your balance", self.amount)
        }
    }
}

fn hours(hours: i64) -> String {
    match hours {
        0 => "less than an hour".into(),
        1 => "1 hour".into(),
        hours => format!("{hours} hours"),
    }
}

fn date(at: Timestamp) -> String {
    at.format("%B %-d, %Y at %H:%M UTC")
}
