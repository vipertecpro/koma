//! Saved posts: a fan's private list, newest saved first. Nobody else, staff included, reads it
//! through any page or endpoint, and a post's card says "saved" only to the fan who saved it.

use laravel::db;

use crate::actions::blocks::Visibility;
use crate::actions::posts::{self, Cover, Feed, PAGE, Reader};
use crate::models::User;

/// Saves a post for later. Saving it again changes nothing.
pub async fn save(fan: &User, post_id: i64) -> laravel::Result<()> {
    let user_id = fan.id;
    db::query!(
        "INSERT INTO saved_posts (user_id, post_id, created_at) VALUES ({user_id}, {post_id}, now()) \
         ON CONFLICT (user_id, post_id) DO NOTHING"
    )
    .statement()
    .await?;

    Ok(())
}

pub async fn unsave(fan: &User, post_id: i64) -> laravel::Result<()> {
    let user_id = fan.id;
    db::query!("DELETE FROM saved_posts WHERE user_id = {user_id} AND post_id = {post_id}")
        .delete()
        .await?;

    Ok(())
}

#[derive(db::FromRow)]
struct Saved {
    id: i64,
    post_id: i64,
}

/// A page of the fan's saved posts, newest saved first. The cursor is the save, not the post, so
/// an old post saved today comes first. Posts since removed, by authors since banned, or by fans a
/// block now stands between (track B) are skipped before the LIMIT; the save stays, so they return
/// if the post is restored or the block lifted. A mute doesn't hide what the fan chose to keep.
///
/// Track C: a post saved in a club stays only while the club may be read: public, or private with
/// the fan still a member, and not suspended. A page's post follows the page, and a block of the
/// fan who wrote it doesn't hide it, since that would say who manages the page.
pub async fn page(fan: &User, before: Option<i64>) -> laravel::Result<Feed> {
    let (user_id, before, limit) = (fan.id, before.unwrap_or(i64::MAX), PAGE + 1);
    let visibility = Visibility::of(Some(user_id)).await?;
    let hidden = visibility.everywhere();
    let saved = db::query!(
        "SELECT s.id, s.post_id FROM saved_posts s JOIN posts ON posts.id = s.post_id \
         WHERE s.user_id = {user_id} AND s.id < {before} AND posts.removed_at IS NULL \
         AND NOT EXISTS (SELECT 1 FROM users b WHERE b.id = posts.user_id AND b.banned_at IS NOT NULL) \
         AND (posts.page_id IS NOT NULL OR posts.user_id <> ALL(string_to_array({hidden}, ',')::bigint[])) \
         AND (posts.club_id IS NULL OR EXISTS (SELECT 1 FROM clubs c WHERE c.id = posts.club_id \
              AND c.suspended_at IS NULL AND (c.visibility = 'public' OR EXISTS (SELECT 1 FROM club_members m \
              WHERE m.club_id = c.id AND m.user_id = {user_id})))) \
         AND (posts.page_id IS NULL OR EXISTS (SELECT 1 FROM pages pg WHERE pg.id = posts.page_id \
              AND pg.suspended_at IS NULL)) \
         ORDER BY s.id DESC LIMIT {limit}"
    )
    .select_as::<Saved>()
    .await?;

    let next = (saved.len() as i64 > PAGE).then(|| saved[PAGE as usize - 1].id);
    let ids: Vec<i64> = saved.iter().take(PAGE as usize).map(|saved| saved.post_id).collect();

    Ok(Feed {
        posts: posts::hydrate(&ids, Reader::Fan(Some(fan.id)), Cover::Marked, hidden).await?,
        next,
    })
}
