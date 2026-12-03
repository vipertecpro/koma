use laravel::db::AnyTransaction;

/// Track A: notifications (docs/14).
///
/// - One row per group a fan sees ("Aiko and 3 others reacted to your post"), not per event. While
///   a group is unread, new events join it: the partial unique index allows one open group per
///   key. Once read, the next event opens a new group.
/// - `seq` orders the list. It is taken again whenever a group gains someone, so a busy group
///   moves to the top and the list pages by `seq` alone.
/// - Who did it lives in `notification_actors`, one row per fan per group, so a fan who reacts,
///   takes it back and reacts again counts once.
/// - The subject is a real foreign key (post, comment or character), so deleting it deletes the
///   notification too.
/// - `notification_mutes` lists the kinds a fan turned off.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        "CREATE SEQUENCE notifications_seq",
        "CREATE TABLE notifications ( \
            id bigserial PRIMARY KEY, \
            user_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
            kind text NOT NULL CHECK (kind IN ('follow', 'reaction', 'comment', 'reply', 'mention', 'oshi_birthday')), \
            group_key text NOT NULL CHECK (length(group_key) BETWEEN 1 AND 100), \
            post_id bigint REFERENCES posts (id) ON DELETE CASCADE, \
            comment_id bigint REFERENCES comments (id) ON DELETE CASCADE, \
            character_id bigint REFERENCES characters (id) ON DELETE CASCADE, \
            seq bigint NOT NULL DEFAULT nextval('notifications_seq'), \
            read_at timestamp, \
            created_at timestamp NOT NULL DEFAULT now(), \
            updated_at timestamp NOT NULL DEFAULT now())",
        "ALTER SEQUENCE notifications_seq OWNED BY notifications.seq",
        "CREATE UNIQUE INDEX notifications_open_index ON notifications (user_id, group_key) WHERE read_at IS NULL",
        "CREATE INDEX notifications_list_index ON notifications (user_id, seq DESC)",
        "CREATE INDEX notifications_post_index ON notifications (post_id) WHERE post_id IS NOT NULL",
        "CREATE INDEX notifications_comment_index ON notifications (comment_id) WHERE comment_id IS NOT NULL",
        "CREATE INDEX notifications_character_index ON notifications (character_id) WHERE character_id IS NOT NULL",
        "CREATE TABLE notification_actors ( \
            notification_id bigint NOT NULL REFERENCES notifications (id) ON DELETE CASCADE, \
            actor_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
            created_at timestamp NOT NULL DEFAULT now(), \
            PRIMARY KEY (notification_id, actor_id))",
        "CREATE INDEX notification_actors_latest_index ON notification_actors (notification_id, created_at DESC)",
        "CREATE INDEX notification_actors_actor_index ON notification_actors (actor_id)",
        "CREATE TABLE notification_mutes ( \
            user_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
            kind text NOT NULL CHECK (kind IN ('follow', 'reaction', 'comment', 'reply', 'mention', 'oshi_birthday')), \
            created_at timestamp NOT NULL DEFAULT now(), \
            PRIMARY KEY (user_id, kind))",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
