use laravel::db::AnyTransaction;

/// Decisions: what staff decided about a post, a comment or a fan, from the Proof desk or straight
/// from The Desk's post, comment and person pages. Every report a decision settles points at it,
/// so the reporter hears the outcome, and the fan it was about can see it (and, later, appeal
/// it). `decided_by` is kept for staff and the audit log; nothing fan-facing reads it.
///
/// `reversed_at` marks a decision staff undid afterwards: a restored post, a lifted suspension or
/// ban. The decision stays, so the history reads true.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        "CREATE TABLE decisions ( \
             id bigserial PRIMARY KEY, \
             target_type text NOT NULL, \
             target_id bigint NOT NULL, \
             target_user_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
             outcome text NOT NULL, \
             reason text NOT NULL, \
             days integer, \
             decided_by bigint REFERENCES users (id) ON DELETE SET NULL, \
             created_at timestamptz NOT NULL DEFAULT now(), \
             reversed_at timestamptz, \
             reversed_by bigint REFERENCES users (id) ON DELETE SET NULL, \
             CONSTRAINT decisions_target_type_check CHECK (target_type IN ('post', 'comment', 'user')), \
             CONSTRAINT decisions_outcome_check CHECK (outcome IN ('dismissed', 'removed', 'warned', 'suspended', 'banned')), \
             CONSTRAINT decisions_reason_length CHECK (char_length(reason) BETWEEN 1 AND 500), \
             CONSTRAINT decisions_days_check CHECK ((outcome = 'suspended') = (days IS NOT NULL) AND (days IS NULL OR days BETWEEN 1 AND 365)), \
             CONSTRAINT decisions_removed_check CHECK (outcome <> 'removed' OR target_type IN ('post', 'comment')), \
             CONSTRAINT decisions_reversed_check CHECK (reversed_at IS NOT NULL OR reversed_by IS NULL))",
        // A report is open until a decision closes it.
        "ALTER TABLE reports ADD COLUMN decision_id bigint REFERENCES decisions (id) ON DELETE SET NULL",
        "ALTER TABLE reports ADD CONSTRAINT reports_decision_check CHECK (status = 'closed' OR decision_id IS NULL)",
        "CREATE INDEX reports_decision_index ON reports (decision_id)",
        // "From the moderators" in Settings → Safety, and a fan's history on the Proof desk.
        "CREATE INDEX decisions_target_user_index ON decisions (target_user_id, id DESC)",
        // The latest decision about one thing, and the reversal lookups.
        "CREATE INDEX decisions_target_index ON decisions (target_type, target_id, id DESC)",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
