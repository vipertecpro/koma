use laravel::db::AnyTransaction;

/// The merge gate for track C: clubs, pages and events notify.
///
/// - `club` (a request to join, for the club's owner and moderators; being let in, for the fan),
///   `page` (being made a manager; the answer to a verification request) and `event` (a new time,
///   a cancellation, a reminder a day and an hour before) join the kinds a fan can switch off.
///   None has an actor: a club's or a page's event speaks as the club or the page, and a
///   verification is answered by staff, so the bell never names the person behind it.
/// - Each carries its subject, so deleting a club, page or event deletes its notifications, and
///   the list can check the fan may still see it when it's read.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        "ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check, \
             ADD CONSTRAINT notifications_kind_check CHECK (kind IN ('follow', 'reaction', 'comment', 'reply', \
                 'mention', 'oshi_birthday', 'message', 'group_added', 'club', 'page', 'event'))",
        "ALTER TABLE notification_mutes DROP CONSTRAINT notification_mutes_kind_check, \
             ADD CONSTRAINT notification_mutes_kind_check CHECK (kind IN ('follow', 'reaction', 'comment', 'reply', \
                 'mention', 'oshi_birthday', 'message', 'group_added', 'club', 'page', 'event'))",
        "ALTER TABLE notifications ADD COLUMN club_id bigint REFERENCES clubs (id) ON DELETE CASCADE, \
             ADD COLUMN page_id bigint REFERENCES pages (id) ON DELETE CASCADE, \
             ADD COLUMN event_id bigint REFERENCES events (id) ON DELETE CASCADE",
        "CREATE INDEX notifications_club_index ON notifications (club_id) WHERE club_id IS NOT NULL",
        "CREATE INDEX notifications_page_index ON notifications (page_id) WHERE page_id IS NOT NULL",
        "CREATE INDEX notifications_event_index ON notifications (event_id) WHERE event_id IS NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
