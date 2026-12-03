use laravel::db::AnyTransaction;

/// Reports: a fan telling staff that a post, a comment or a profile breaks the guidelines. The
/// target is a type and an id rather than a foreign key, so messages, listings and clubs can be
/// reported later by widening `reports_target_type_check`. `target_user_id` is whose thing it is,
/// kept so The Desk can show everything reported about one fan, and so the report goes when their
/// account does. `excerpt` is the text as it stood when reported: staff judge what the reporter
/// saw, even if the author edits or deletes it afterwards.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        "CREATE TABLE reports ( \
             id bigserial PRIMARY KEY, \
             reporter_id bigint REFERENCES users (id) ON DELETE SET NULL, \
             target_type text NOT NULL, \
             target_id bigint NOT NULL, \
             target_user_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
             reason text NOT NULL, \
             note text, \
             excerpt text, \
             status text NOT NULL DEFAULT 'open', \
             created_at timestamptz NOT NULL DEFAULT now(), \
             closed_at timestamptz, \
             CONSTRAINT reports_target_type_check CHECK (target_type IN ('post', 'comment', 'user')), \
             CONSTRAINT reports_reason_check CHECK (reason IN ('spoiler', 'spam', 'harassment', 'hate', \
                 'sexual', 'child_safety', 'violence', 'self_harm', 'impersonation', 'privacy', 'copyright', 'other')), \
             CONSTRAINT reports_note_length CHECK (char_length(note) <= 500), \
             CONSTRAINT reports_excerpt_length CHECK (char_length(excerpt) <= 1000), \
             CONSTRAINT reports_status_check CHECK (status IN ('open', 'closed')), \
             CONSTRAINT reports_closed_at_check CHECK ((status = 'open') = (closed_at IS NULL)))",
        // One open report per fan per thing: a second tap says "already reported" instead of
        // stacking the queue. Once staff close it, the same fan may report it again.
        "CREATE UNIQUE INDEX reports_one_open_index ON reports (reporter_id, target_type, target_id) \
             WHERE status = 'open'",
        // The Desk's queue groups open reports by what they're about.
        "CREATE INDEX reports_queue_index ON reports (target_type, target_id) WHERE status = 'open'",
        // "Your reports" in Settings → Safety, newest first.
        "CREATE INDEX reports_reporter_index ON reports (reporter_id, id DESC)",
        // Everything reported about one fan, and the cascade when their account goes.
        "CREATE INDEX reports_target_user_index ON reports (target_user_id, id DESC)",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
