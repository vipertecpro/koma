use laravel::db::AnyTransaction;

/// Every phone token now has an expiry, moved 90 days on each time it's used (see `http::guards`);
/// tokens issued before this get one counted from when they were last used. And a two-step code
/// works once: the 30-second step of the last code accepted is kept, so it can't be replayed.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "UPDATE api_tokens SET expires_at = coalesce(last_used_at, created_at) + interval '90 days' \
         WHERE expires_at IS NULL",
    )
    .statement()
    .await?;
    tx.query("ALTER TABLE api_tokens ALTER COLUMN expires_at SET NOT NULL")
        .statement()
        .await?;
    tx.query("ALTER TABLE users ADD COLUMN two_factor_last_step bigint")
        .statement()
        .await?;

    Ok(())
}
