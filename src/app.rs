use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, account_guard, security_headers};
use crate::models::User;
use crate::routes;
use crate::support::mailpit::MailpitTransport;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_config(|config, env| {
            let url = env
                .get::<String>("MAILPIT_URL")
                .unwrap_or_else(|| "http://127.0.0.1:8025".into());
            config.set(MailpitConfig { url });
            config.mail.add_mailer("mailpit", MailerConfig::custom("mailpit"));
        })
        .with_services(|app| {
            app.mail().extend("mailpit", async |app, _mailer| {
                let url = app.config().section::<MailpitConfig>().url.clone();

                Ok(MailpitTransport { url })
            });
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            // Herd (and nginx on a server) terminate TLS on this machine and forward over loopback.
            // Trusting only loopback keeps redirects on https:// without believing a remote client's
            // X-Forwarded-* headers.
            middleware.trust_proxies(["127.0.0.1", "::1"]);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(account_guard)
                    .append(security_headers);
            });
        })
}

/// Where the local Mailpit inbox listens, for the `mailpit` mailer.
pub struct MailpitConfig {
    pub url: String,
}

pub fn create() -> Application {
    configure().create()
}
