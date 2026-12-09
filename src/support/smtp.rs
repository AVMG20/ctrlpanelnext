//! An SMTP mail transport, since Laravel for Rust ships only HTTP API transports. Locally it
//! delivers to Mailpit (`MAIL_HOST=127.0.0.1`, `MAIL_PORT=1025`, `MAIL_ENCRYPTION=none`).

use laravel::mail::{Address, Email, SentMessage, Transport};
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

use crate::config::mail::Smtp;

pub struct SmtpTransport {
    client: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    pub fn new(smtp: &Smtp) -> laravel::Result<Self> {
        let mut builder = match smtp.encryption.as_str() {
            "tls" | "ssl" => AsyncSmtpTransport::<Tokio1Executor>::relay(&smtp.host)?,
            "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&smtp.host)?,
            "none" | "" => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&smtp.host),
            other => {
                return Err(laravel::Error::msg(format!(
                    "MAIL_ENCRYPTION must be tls, starttls, or none, not `{other}`"
                )));
            }
        }
        .port(smtp.port);

        if let (Some(username), Some(password)) = (&smtp.username, &smtp.password) {
            builder = builder.credentials(Credentials::new(username.clone(), password.clone()));
        }

        Ok(Self {
            client: builder.build(),
        })
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let recipients = email
            .to()
            .iter()
            .chain(email.cc())
            .chain(email.bcc())
            .map(mailbox)
            .collect::<laravel::Result<Vec<_>>>()?;

        let envelope = Envelope::new(Some(mailbox(email.from())?), recipients)?;
        let response = self.client.send_raw(&envelope, &email.to_mime().await?).await?;

        Ok(SentMessage::new(response.message().collect::<Vec<_>>().join(" ")))
    }
}

fn mailbox(address: &Address) -> laravel::Result<lettre::Address> {
    Ok(address.email().parse()?)
}
