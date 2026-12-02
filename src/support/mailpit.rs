use laravel::http::client;
use laravel::mail::{Email, SentMessage, Transport};
use serde::Deserialize;
use serde_json::{Value, json};

/// Delivers mail to a local Mailpit inbox through its HTTP send API, so development email is
/// readable at http://127.0.0.1:8025 without an SMTP library. Production uses Resend instead.
pub struct MailpitTransport {
    pub url: String,
}

#[derive(Deserialize)]
struct Sent {
    #[serde(rename = "ID")]
    id: String,
}

impl Transport for MailpitTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let to: Vec<Value> = email
            .to()
            .iter()
            .map(|address| json!({ "Email": address.email(), "Name": address.name().unwrap_or_default() }))
            .collect();

        let sent: Sent = client::post(format!("{}/api/v1/send", self.url.trim_end_matches('/')))
            .json(json!({
                "From": { "Email": email.from().email(), "Name": email.from().name().unwrap_or_default() },
                "To": to,
                "Subject": email.subject(),
                "HTML": email.html().unwrap_or_default(),
                "Text": email.text().unwrap_or_default(),
            }))
            .ensure_successful()
            .await?
            .json()?;

        Ok(SentMessage::new(sent.id))
    }
}
