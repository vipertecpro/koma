use laravel::db::AnyTransaction;

/// The merge gate for tracks A, B and D: messages become reportable and notify.
///
/// - **Reports of messages.** `message` joins the report and decision kinds (never `removed`:
///   `decisions_removed_check` still allows that for posts and comments only). The placeholder view
///   track D left becomes the real one, over open reports only: while a report waits, staff may read
///   the message (audited) and the sweep keeps it; once decided it's private again and disappears
///   on time.
/// - **Message notifications.** `message` (one group per conversation) and `group_added` join the
///   kinds, with the conversation as the subject, so deleting a conversation deletes its
///   notifications too.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        "ALTER TABLE reports DROP CONSTRAINT reports_target_type_check, \
             ADD CONSTRAINT reports_target_type_check CHECK (target_type IN ('post', 'comment', 'user', 'message'))",
        "ALTER TABLE decisions DROP CONSTRAINT decisions_target_type_check, \
             ADD CONSTRAINT decisions_target_type_check CHECK (target_type IN ('post', 'comment', 'user', 'message'))",
        "CREATE OR REPLACE VIEW reported_messages AS \
         SELECT target_id AS message_id, min(created_at) AS first_reported_at, count(*) AS reports_count \
         FROM reports WHERE target_type = 'message' AND status = 'open' GROUP BY target_id",
        "ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check, \
             ADD CONSTRAINT notifications_kind_check CHECK (kind IN ('follow', 'reaction', 'comment', 'reply', \
                 'mention', 'oshi_birthday', 'message', 'group_added'))",
        "ALTER TABLE notification_mutes DROP CONSTRAINT notification_mutes_kind_check, \
             ADD CONSTRAINT notification_mutes_kind_check CHECK (kind IN ('follow', 'reaction', 'comment', 'reply', \
                 'mention', 'oshi_birthday', 'message', 'group_added'))",
        "ALTER TABLE notifications ADD COLUMN conversation_id bigint REFERENCES conversations (id) ON DELETE CASCADE",
        "CREATE INDEX notifications_conversation_index ON notifications (conversation_id) \
             WHERE conversation_id IS NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
