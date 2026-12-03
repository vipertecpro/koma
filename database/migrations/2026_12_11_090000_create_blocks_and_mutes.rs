use laravel::db::AnyTransaction;

/// Blocking and muting, one row per pair. A block works both ways (neither fan sees the other);
/// a mute only hides the muted fan's posts and comments from the one who muted them, and nobody
/// is told. Both tables are read from either side, so each has an index the other way round.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        "CREATE TABLE blocks ( \
             blocker_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
             blocked_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
             created_at timestamptz NOT NULL DEFAULT now(), \
             PRIMARY KEY (blocker_id, blocked_id), \
             CONSTRAINT blocks_not_self CHECK (blocker_id <> blocked_id))",
        // "Who blocked me?" is asked on every signed-in page, so it needs its own index.
        "CREATE INDEX blocks_blocked_index ON blocks (blocked_id, blocker_id)",
        "CREATE TABLE mutes ( \
             muter_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
             muted_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
             created_at timestamptz NOT NULL DEFAULT now(), \
             PRIMARY KEY (muter_id, muted_id), \
             CONSTRAINT mutes_not_self CHECK (muter_id <> muted_id))",
        // Deleting an account cascades through the muted side too.
        "CREATE INDEX mutes_muted_index ON mutes (muted_id)",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
