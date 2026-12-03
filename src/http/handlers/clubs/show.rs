use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::posts::{self, Reader};
use crate::actions::{clubs, events};
use crate::models::{Club, User};

#[laravel::query]
pub struct Reading {
    before: Option<i64>,
}

/// `/clubs/{slug}`. Everyone sees a club's name and description. Its notices, team and posts
/// are for everyone in a public club and for members in a private one. A suspended club is gone.
pub async fn show(auth: Auth<User>, club: Club, Query(reading): Query<Reading>) -> laravel::Result<Page> {
    if !clubs::is_visible(&club) {
        return Err(laravel::abort(404));
    }
    let viewer = auth.user().await?.map(|viewer| viewer.id);
    let standing = clubs::standing(club.id, viewer).await?;
    let readable = clubs::can_read(&club, &standing);

    let (notices, team, feed) = match readable {
        true => (
            clubs::notices(club.id).await?,
            clubs::team(club.id).await?,
            posts::in_club(club.id, Reader::Fan(viewer), reading.before).await?,
        ),
        false => (
            Vec::new(),
            Vec::new(),
            posts::Feed {
                posts: Vec::new(),
                next: None,
            },
        ),
    };
    let requests_count = match standing.moderates() {
        true => Some(clubs::requests_count(club.id).await?),
        false => None,
    };

    let upcoming = match readable {
        true => events::hosted_by(Some(club.id), None, Reader::Fan(viewer)).await?,
        false => Vec::new(),
    };

    Ok(inertia::render(
        "Clubs/Show",
        props! {
            club => clubs::detail(&club).await?,
            standing,
            readable,
            notices,
            team,
            posts => inertia::merge(feed.posts),
            older => feed.next,
            requests_count,
            events => upcoming,
        },
    ))
}
