use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};

use crate::http::resources::{PersonSummary, Profile};
use crate::models::User;

/// Signed-in home. Until posts exist (M3), it welcomes the fan and suggests people to follow.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let suggestions: Vec<PersonSummary> = suggested_people(&user).await?.iter().map(PersonSummary::from).collect();

    Ok(inertia::render(
        "Home",
        props! {
            me => Profile::from(&user),
            suggestions,
        },
    ))
}

/// The most-followed people this fan doesn't follow yet. A cheap query even with a million fans:
/// it walks the newest-first index and takes popular accounts from the top...
async fn suggested_people(user: &User) -> laravel::Result<Vec<User>> {
    let user_id = user.id;
    let ids: Vec<i64> = db::query!(
        "SELECT id FROM users \
         WHERE id <> {user_id} AND banned_at IS NULL \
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
