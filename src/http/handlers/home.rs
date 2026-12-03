use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};

use crate::actions::characters::{oshi_card, spotlights};
use crate::actions::{birthdays, discovery};
use crate::http::resources::{PersonSummary, Profile, SeriesCard};
use crate::models::User;

/// Signed-in home. Until posts exist (M3), it welcomes the fan and suggests people to follow.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let suggestions: Vec<PersonSummary> = suggested_people(&user).await?.iter().map(PersonSummary::from).collect();
    let continuing: Vec<serde_json::Value> = discovery::continue_watching(user.id, 12)
        .await?
        .iter()
        .map(|(series, progress)| serde_json::json!({ "series": SeriesCard::from(series), "progress": progress }))
        .collect();
    let featured = discovery::featured().await?;
    let cards = |series: Vec<crate::models::Series>| series.iter().map(SeriesCard::from).collect::<Vec<_>>();
    let today = birthdays::today()?;

    Ok(inertia::render(
        "Home",
        props! {
            me => Profile::from(&user),
            oshi => oshi_card(&user, today).await?,
            born_today => spotlights(&birthdays::born_today(today, 12).await?).await?,
            suggestions,
            continuing,
            featured => featured.as_ref().map(|series| serde_json::json!({
                "series": SeriesCard::from(series),
                "synopsis": series.synopsis,
                "synopsis_url": series.synopsis_url,
            })),
            popular => cards(discovery::popular(18).await?),
            airing => cards(discovery::airing(18).await?),
            top_rated => cards(discovery::top_rated(18).await?),
        },
    ))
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
