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

/// What fans may do with posts. Only the author deletes their own; staff remove posts from
/// The Desk instead (see `DeskPolicy::remove_post`), which keeps them so the removal can be undone.
pub struct PostPolicy;

#[policy]
impl PostPolicy {
    /// A post staff removed stays until they've reviewed it, so the evidence and the way back
    /// both survive.
    pub async fn delete(user: &User, post: &Post) -> laravel::Result<Access> {
        Ok(match (post.user_id == user.id, post.removed_at.is_some()) {
            (false, _) => Access::deny_as_not_found(),
            (true, true) => Access::deny("Staff removed this post, so it stays until they've reviewed it."),
            (true, false) => Access::allow(),
        })
    }
}
