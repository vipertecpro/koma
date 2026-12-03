use laravel::db::AnyTransaction;

/// Comments on posts, and replies to comments. A reply always hangs off a thread's first comment
/// (`parent_id`), however deep the conversation feels, so a thread is one indexed range to read.
/// Like posts, comments are removed by staff rather than deleted, so a removal can be undone.
///
/// The counts are kept on the rows people read most: `posts.comments_count` (live comments and
/// replies) and `comments.replies_count` (live replies), so a feed never counts on the fly.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("comments", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("parent_id").nullable().references("comments").cascade_on_delete();
            table.text("body");
            table.boolean("spoiler").default(false);
            table.integer("replies_count").default(0);
            table.timestamp("removed_at").nullable();
            table.foreign_id("removed_by").nullable().references("users").null_on_delete();
            table.string("removal_reason").length(300).nullable();
            table.timestamps();
        })
        .await?;

    tx.query("ALTER TABLE posts ADD COLUMN comments_count integer NOT NULL DEFAULT 0")
        .statement()
        .await?;

    for statement in [
        "ALTER TABLE comments ADD CONSTRAINT comments_body_length \
         CHECK (char_length(body) <= 1000 AND char_length(btrim(body)) > 0)",
        "ALTER TABLE comments ADD CONSTRAINT comments_not_own_parent CHECK (parent_id IS NULL OR parent_id <> id)",
        // A post's threads, newest first. Replies and removed comments never appear in this list.
        "CREATE INDEX comments_post_index ON comments (post_id, id DESC) \
         WHERE parent_id IS NULL AND removed_at IS NULL",
        // A thread's replies, oldest first. Not partial: deleting a comment cascades through it.
        "CREATE INDEX comments_thread_index ON comments (parent_id, id) WHERE parent_id IS NOT NULL",
        // Deleting a post cascades to every comment on it, removed or not.
        "CREATE INDEX comments_post_id_index ON comments (post_id)",
        "CREATE INDEX comments_author_index ON comments (user_id, id DESC)",
        "CREATE INDEX comments_removed_index ON comments (id DESC) WHERE removed_at IS NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
