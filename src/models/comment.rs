use laravel::auth::{Access, policy};
use laravel::db;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Post, User};

/// A comment on a post, or a reply in a comment's thread (`parent_id` is the thread's first comment).
#[model]
pub struct Comment {
    pub id: i64,
    pub post_id: i64,
    pub user_id: i64,
    pub parent_id: Option<i64>,
    pub body: String,
    #[default]
    pub spoiler: bool,
    #[default]
    pub replies_count: i32,
    pub removed_at: Option<Timestamp>,
    pub removed_by: Option<i64>,
    pub removal_reason: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub post: BelongsTo<Post>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(Comment)]
pub struct CommentFactory;

impl CommentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Comment> {
        create!(Comment {
            post: Post::factory(),
            user: User::factory(),
            body: fake.sentence(),
        })
    }
}

/// Who may delete a comment: whoever wrote it, and the author of the post it's on, who keeps
/// their own conversation tidy. Staff remove comments from The Desk instead.
pub struct CommentPolicy;

#[policy]
impl CommentPolicy {
    /// What staff removed stays until they've reviewed it: the comment itself, and a thread with a
    /// removed reply in it.
    pub async fn delete(user: &User, comment: &Comment) -> laravel::Result<Access> {
        let allowed = comment.user_id == user.id
            || matches!(Post::find(comment.post_id).await?, Some(post) if post.user_id == user.id);
        if !allowed || comment.removed_at.is_some() {
            return Ok(Access::deny_as_not_found());
        }

        let id = comment.id;
        let holds_removed = comment.parent_id.is_none()
            && db::query!("SELECT EXISTS (SELECT 1 FROM comments WHERE parent_id = {id} AND removed_at IS NOT NULL)")
                .scalar::<bool>()
                .await?
                .unwrap_or(false);

        Ok(match holds_removed {
            true => Access::deny("Staff removed a reply in this thread, so it stays until they've reviewed it."),
            false => Access::allow(),
        })
    }
}
