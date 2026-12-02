use laravel::db::AnyTransaction;

/// What fans say: a post of up to 2,000 characters and four pictures, optionally about a series
/// or one of its episodes, and marked as a spoiler by its author. Staff remove posts rather than
/// delete them, so a removal can be undone and the author can see why.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("posts", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.text("body");
            table.foreign_id("series_id").nullable().references("series").null_on_delete();
            table.integer("episode_number").nullable();
            table.boolean("spoiler").default(false);
            table.small_integer("images_count").default(0);
            table.timestamp("removed_at").nullable();
            table.foreign_id("removed_by").nullable().references("users").null_on_delete();
            table.string("removal_reason").length(300).nullable();
            table.timestamps();
        })
        .await?;

    for statement in [
        "ALTER TABLE posts ADD CONSTRAINT posts_body_length CHECK (char_length(body) <= 2000)",
        "ALTER TABLE posts ADD CONSTRAINT posts_has_content CHECK (char_length(btrim(body)) > 0 OR images_count > 0)",
        "ALTER TABLE posts ADD CONSTRAINT posts_images_count CHECK (images_count BETWEEN 0 AND 4)",
        "ALTER TABLE posts ADD CONSTRAINT posts_episode_needs_series CHECK (episode_number IS NULL OR series_id IS NOT NULL)",
        // If an episode is ever deleted, its posts stay about the series.
        "ALTER TABLE posts ADD CONSTRAINT posts_episode_foreign FOREIGN KEY (series_id, episode_number) \
         REFERENCES episodes (series_id, number) ON DELETE SET NULL (episode_number)",
        "CREATE INDEX posts_author_index ON posts (user_id, id DESC) WHERE removed_at IS NULL",
        "CREATE INDEX posts_episode_index ON posts (series_id, episode_number, id DESC) \
         WHERE removed_at IS NULL AND series_id IS NOT NULL",
        "CREATE INDEX posts_removed_index ON posts (id DESC) WHERE removed_at IS NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    tx.schema()
        .create("post_images", |table| {
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.small_integer("position");
            table.string("path").length(120);
            table.integer("width");
            table.integer("height");
            table.string("alt").length(300).default("");
            table.string("colour").length(7);

            table.primary(["post_id", "position"]);
        })
        .await?;

    tx.query(
        "INSERT INTO role_permissions (role_id, permission) \
         SELECT id, 'content.moderate' FROM roles WHERE slug IN ('owner', 'admin', 'moderator') \
         ON CONFLICT DO NOTHING",
    )
    .statement()
    .await?;

    Ok(())
}
