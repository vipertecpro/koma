use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("pronouns").length(30).nullable();
            table.jsonb("links").default("[]");
            table.jsonb("favourite_genres").default("[]");
            table.string("avatar_path").nullable();
            table.string("cover_path").nullable();
            table.big_integer("followers_count").default(0);
            table.big_integer("following_count").default(0);
            table.timestamp("verified_at").nullable();
            table.timestamp("onboarded_at").nullable();
            table.timestamp("last_seen_at").nullable();
            table.timestamp("suspended_until").nullable();
            table.timestamp("banned_at").nullable();
            table.string("moderation_note").length(500).nullable();
            table.text("two_factor_secret").nullable();
            table.text("two_factor_recovery_codes").nullable();
            table.timestamp("two_factor_confirmed_at").nullable();
        })
        .await?;

    tx.query("CREATE INDEX users_created_at_id_index ON users (created_at DESC, id DESC)")
        .statement()
        .await?;
    tx.query("CREATE INDEX users_popular_index ON users (followers_count DESC, id) WHERE banned_at IS NULL")
        .statement()
        .await?;
    tx.query("CREATE INDEX users_name_trgm_index ON users USING gin (lower(name) gin_trgm_ops)")
        .statement()
        .await?;
    tx.query("CREATE INDEX users_handle_trgm_index ON users USING gin (handle gin_trgm_ops)")
        .statement()
        .await?;

    Ok(())
}
