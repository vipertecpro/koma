use laravel::console::{Console, command};
use laravel::db::{self, sqlx::Postgres};

use crate::actions::comments::RECOUNT;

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

    Ok(())
}
