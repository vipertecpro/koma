use laravel::console::{Console, command};
use laravel::db::{self, sqlx::Postgres};

use crate::actions::comments::RECOUNT;
use crate::actions::{hashtags, reactions};

/// Sets every thread's reply count and every post's comment count to what the rows say, and
/// reports how many were wrong. The app keeps them right as people comment; this repairs them
/// after someone edits the database by hand.
#[command("koma:recount")]
pub async fn recount(console: &mut Console) -> laravel::Result<()> {
    let connection = db::default_connection_for::<Postgres>()?;
    let [threads, posts] = RECOUNT;
    let threads = connection.query(threads).update().await?;
    let posts = connection.query(posts).update().await?;

    console.success(format!("{threads} reply counts and {posts} comment counts corrected."));

    // Track A: reaction counts and hashtag counts.
    let [on_posts, on_comments] = reactions::RECOUNT;
    let mut reactions = 0;
    for statement in [on_posts, on_comments] {
        reactions += connection.query(statement).scalar::<i64>().await?.unwrap_or(0);
    }
    let tags = connection.query(hashtags::RECOUNT).update().await?;
    console.success(format!(
        "{reactions} reaction counts and {tags} hashtag counts corrected."
    ));

    Ok(())
}
