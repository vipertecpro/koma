use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::posts::{self, Reader};
use crate::actions::{follows, oshi, pilgrimage};
use crate::http::handlers::characters::spotlights;
use crate::http::resources::Profile;
use crate::models::{Standing, User};

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// `/@handle`. Banned accounts disappear; everyone else, signed in or not, sees the profile and
/// its posts, twenty at a time.
pub async fn show(auth: Auth<User>, user: User, Query(cursor): Query<Cursor>) -> laravel::Result<Page> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }

    let viewer = auth.user().await?;
    let following = match &viewer {
        Some(viewer) => follows::is_following(viewer.id, user.id).await?,
        None => false,
    };
    let is_self = viewer.as_ref().is_some_and(|viewer| viewer.id == user.id);
    let feed = posts::by_author(
        user.id,
        Reader::Fan(viewer.as_ref().map(|viewer| viewer.id)),
        cursor.before,
    )
    .await?;

    Ok(inertia::render(
        "profiles/Show",
        props! {
            profile => Profile::from(&user),
            oshi => match oshi::of(&user).await? {
                Some(character) => spotlights(&[character]).await?.into_iter().next(),
                None => None,
            },
            stamps => pilgrimage::stamps(user.id).await?,
            following,
            is_self,
            posts => inertia::merge(feed.posts),
            older => feed.next,
        },
    ))
}
