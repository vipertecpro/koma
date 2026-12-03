use laravel::db::AnyTransaction;

/// The two indexes the home feed reads (docs/12). The feed is a pull: one statement asks each
/// source (a fan followed, a series watched, the reader themself) for its newest posts, so it
/// needs every source's posts in id order. `posts_author_index` already serves fans; this adds
/// the same for series, and a tiny index of banned accounts for the visible-author check.
///
/// Both predicates are parameter-free, so a cached generic plan can still prove them.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        // posts_episode_index can't serve this: it orders by episode before id. INCLUDE (user_id)
        // lets the visible-author check run without visiting the table.
        "CREATE INDEX posts_series_index ON posts (series_id, id DESC) INCLUDE (user_id) \
         WHERE removed_at IS NULL AND series_id IS NOT NULL",
        // A handful of rows, so "is this author banned?" is one probe of a one-page index.
        "CREATE INDEX users_banned_index ON users (id) WHERE banned_at IS NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
