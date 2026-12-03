use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

/// Something a fan said, optionally about a series or one of its episodes.
#[model]
pub struct Post {
    pub id: i64,
    pub user_id: i64,
    pub body: String,
    pub series_id: Option<i64>,
    pub episode_number: Option<i32>,
    #[default]
    pub spoiler: bool,
    #[default]
    pub images_count: i16,
    #[default]
    pub comments_count: i32,
    pub removed_at: Option<Timestamp>,
    pub removed_by: Option<i64>,
    pub removal_reason: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(Post)]
pub struct PostFactory;

impl PostFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Post> {
        create!(Post {
            user: User::factory(),
            body: fake.sentence(),
        })
    }
}

/// What fans may do with posts. The author deletes their own, and so do the people who run the
/// place it was written in (track C): a club's owner and moderators for posts in their club, a
/// page's owner for posts written as the page. Staff remove posts from The Desk instead (see
/// `DeskPolicy::remove_post`), which keeps them so the removal can be undone.
pub struct PostPolicy;

#[policy]
impl PostPolicy {
    /// A post staff removed stays until they've reviewed it, so the evidence and the way back
    /// both survive.
    pub async fn delete(user: &User, post: &Post) -> laravel::Result<Access> {
        let allowed = post.user_id == user.id || runs_its_place(user.id, post.id).await?;
        Ok(match (allowed, post.removed_at.is_some()) {
            (false, _) => Access::deny_as_not_found(),
            (true, true) => Access::deny("Staff removed this post, so it stays until they've reviewed it."),
            (true, false) => Access::allow(),
        })
    }
}

/// Whether the fan runs the club the post is in, or owns the page it was written as (track C).
async fn runs_its_place(user_id: i64, post_id: i64) -> laravel::Result<bool> {
    Ok(laravel::db::query!(
        "SELECT EXISTS ( \
             SELECT 1 FROM posts p \
             LEFT JOIN club_members cm ON cm.club_id = p.club_id AND cm.user_id = {user_id} \
                 AND cm.role IN ('owner', 'moderator') \
             LEFT JOIN page_managers pm ON pm.page_id = p.page_id AND pm.user_id = {user_id} AND pm.role = 'owner' \
             WHERE p.id = {post_id} AND (cm.user_id IS NOT NULL OR pm.user_id IS NOT NULL))"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}
