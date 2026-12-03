use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, ProvidesScrollMetadata, ScrollMetadata, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::characters::{oshi_card, spotlights};
use crate::actions::posts::PostCard;
use crate::actions::{birthdays, discovery, feed};
use crate::http::resources::{PersonSummary, Profile, SeriesCard};
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// One page of the feed as Inertia's `<InfiniteScroll>` reads it: the posts under `data`, and
/// the cursor for the next page in the scroll metadata, so the client asks for `?before=`.
/// Also the shape of the saved list and a tag's page.
#[derive(Serialize)]
pub(crate) struct FeedPage {
    pub(crate) data: Vec<PostCard>,
    #[serde(skip)]
    pub(crate) before: Option<i64>,
    #[serde(skip)]
    pub(crate) next: Option<i64>,
}

impl ProvidesScrollMetadata for FeedPage {
    fn scroll_metadata(&self) -> ScrollMetadata {
        ScrollMetadata::cursors(
            "before",
            None,
            self.next.map(|id| id.to_string()),
            self.before.map(|id| id.to_string()),
        )
    }
}

/// A fan's home: their feed, with their 推し, where they left off, today's birthdays and people
/// to follow beside it. Scrolling asks for the `feed` prop alone, and every other prop is lazy,
/// so a page of the feed never pays for the rails again.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>, Query(cursor): Query<Cursor>) -> laravel::Result<Page> {
    let me = Profile::from(&user);
    let (reader, for_oshi, for_suggestions) = (user.clone(), user.clone(), user.clone());
    let (user_id, before) = (user.id, cursor.before);
    // track D: realtime "new posts" pill goes here (a live prop on `feed`, or a channel per fan)

    Ok(inertia::render(
        "Home",
        props! {
            me,
            feed => inertia::scroll_with(async move || -> laravel::Result<FeedPage> {
                let page = feed::page(&reader, before).await?;
                Ok(FeedPage { data: page.posts, before, next: page.next })
            }),
            oshi => inertia::lazy(async move || oshi_card(&for_oshi, birthdays::today()?).await),
            continuing => inertia::lazy(async move || continuing(user_id).await),
            born_today => inertia::lazy(async move || {
                spotlights(&birthdays::born_today(birthdays::today()?, 12).await?).await
            }),
            suggestions => inertia::lazy(async move || -> laravel::Result<Vec<PersonSummary>> {
                Ok(suggested_people(&for_suggestions).await?.iter().map(PersonSummary::from).collect())
            }),
        },
    ))
}

async fn continuing(user_id: i64) -> laravel::Result<Vec<serde_json::Value>> {
    Ok(discovery::continue_watching(user_id, 12)
        .await?
        .iter()
        .map(|(series, progress)| serde_json::json!({ "series": SeriesCard::from(series), "progress": progress }))
        .collect())
}

/// The most-followed people this fan doesn't follow yet. A cheap query even with a million fans:
/// it walks the newest-first index and takes popular accounts from the top...
async fn suggested_people(user: &User) -> laravel::Result<Vec<User>> {
    let user_id = user.id;
    // Track B: nobody blocked either way, or muted, is suggested.
    let visibility = crate::actions::blocks::Visibility::of(Some(user_id)).await?;
    let hidden = visibility.in_lists();
    let ids: Vec<i64> = db::query!(
        "SELECT id FROM users \
         WHERE id <> {user_id} AND banned_at IS NULL \
           AND id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
           AND NOT EXISTS (SELECT 1 FROM follows WHERE follower_id = {user_id} AND followee_id = users.id) \
         ORDER BY followers_count DESC, id \
         LIMIT 6"
    )
    .select()
    .await?
    .iter()
    .map(|row| row.try_get::<i64>(0))
    .collect::<Result<_, _>>()?;

    let mut people = User::query().filter(User::id.is_in(ids.clone())).get().await?;
    people.sort_by_key(|person| ids.iter().position(|id| *id == person.id));

    Ok(people)
}
