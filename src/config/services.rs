use laravel::config::Section;

/// Where the local Mailpit inbox listens, for the `mailpit` mailer (`support::mailpit`).
#[derive(Debug, Clone, Section)]
pub struct Mailpit {
    #[env("MAILPIT_URL", default = "http://127.0.0.1:8025")]
    pub url: String,
}
