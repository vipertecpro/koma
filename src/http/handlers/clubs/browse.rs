use laravel::auth::{Auth, Authenticated};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::clubs::{self, ClubForm};
use crate::models::User;

#[laravel::query]
pub struct Browse {
    #[validate(max_length(100))]
    q: Option<String>,
    #[validate(max_length(64))]
    before: Option<String>,
}

/// `/clubs`: the biggest clubs first, a search by name, and the clubs you're in.
pub async fn index(auth: Auth<User>, Query(browse): Query<Browse>) -> laravel::Result<Page> {
    let viewer = auth.user().await?;
    let (found, next) = clubs::browse(browse.q.as_deref(), browse.before.as_deref()).await?;
    let mine = match &viewer {
        Some(viewer) => clubs::mine(viewer.id).await?,
        None => Vec::new(),
    };

    Ok(inertia::render(
        "Clubs/Index",
        props! {
            clubs => inertia::merge(found),
            next,
            q => browse.q.unwrap_or_default(),
            mine,
        },
    ))
}

/// `/clubs/new`, optionally about a series (its page links here).
pub async fn create(Authenticated(_user): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Clubs/Create",
        props! { max_owned => clubs::MAX_OWNED },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ClubForm>,
) -> laravel::Result<Redirect> {
    let club = clubs::start(&user, clubs::settings(form).await?).await?;

    Ok(Redirect::to(format!("/clubs/{}", club.slug)).with("status", "Your club is open."))
}
