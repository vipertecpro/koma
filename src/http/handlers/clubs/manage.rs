use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::clubs::{self, ClubForm};
use crate::http::handlers::clubs::moderating;
use crate::models::{Club, Series, User};

#[laravel::query]
pub struct Cursor {
    #[validate(max_length(64))]
    before: Option<String>,
}

/// `/clubs/{slug}/manage`, for the owner and moderators: requests, members, notices, and for
/// the owner the club's settings and handing it over.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Page> {
    let standing = moderating(&club, &user).await?;
    let (members, next) = clubs::members(club.id, cursor.before.as_deref()).await?;
    let series_slug = match club.series_id {
        Some(id) => Series::find(id).await?.map(|series| series.slug),
        None => None,
    };

    Ok(inertia::render(
        "Clubs/Manage",
        props! {
            club => clubs::detail(&club).await?,
            standing,
            settings => serde_json::json!({
                "name": club.name,
                "description": club.description,
                "visibility": club.visibility,
                "series": series_slug,
            }),
            requests => clubs::requests(club.id).await?,
            members => inertia::merge(members),
            next,
            notices => clubs::notices(club.id).await?,
        },
    ))
}

/// Saving the club's settings. Only the owner may.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Valid(form): Valid<ClubForm>,
) -> laravel::Result<Redirect> {
    if !moderating(&club, &user).await?.owns() {
        return Err(laravel::abort(403));
    }
    clubs::update(&club, clubs::settings(form).await?).await?;

    Ok(Redirect::back().with("status", "Saved."))
}
