use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::http::resources::Me;
use crate::models::User;
use crate::support::permission;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let me = match &user {
            Some(user) => Some(Me::new(user, !permission::of(user.id).await?.is_empty())),
            None => None,
        };
        // Track A: the header's notifications badge (docs/14). Capped, so it costs the same for everyone.
        let unread = match &user {
            Some(user) => Some(crate::actions::notifications::unread(user.id).await?),
            None => None,
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            version => env!("CARGO_PKG_VERSION"),
            repository => "https://github.com/vipertecpro/koma",
            auth => serde_json::json!({ "user": me }),
            // Track A.
            unread => unread,
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            // The header's Browse menu. It never changes between pages, so the client keeps it.
            browse => inertia::once(async || crate::actions::browse::menu()),
            // track D: realtime. Where signed-in pages connect, or null while realtime is off.
            realtime => user.as_ref().and_then(|_| crate::config::realtime::client()),
            // track D: messages. The unread badge on the Messages link.
            messages_unread => match &user {
                Some(user) => Some(crate::actions::messages::unread(user.id).await?),
                None => None,
            },
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
