//! Track A: notifications worked out from the seeded follows, reactions, comments and replies,
//! grouped exactly as `notifications::notify` groups them. Groups whose latest activity is more
//! than two days old are read, so a fan's list shows both states. The same seed gives the same
//! groups.

use laravel::db::{self, sqlx::Postgres};

pub struct Report {
    pub groups: u64,
    pub unread: u64,
}

/// What happened recently, one row per event, as `notify` would have been told.
macro_rules! events {
    () => {
        "WITH events AS ( \
           SELECT f.followee_id AS user_id, 'follow' AS kind, 'follow' AS group_key, NULL::bigint AS post_id, \
                  NULL::bigint AS comment_id, f.follower_id AS actor_id, f.created_at AS at \
           FROM follows f WHERE f.created_at > now() - interval '30 days' \
           UNION ALL \
           SELECT p.user_id, 'reaction', 'reaction:post:' || p.id, p.id, NULL, r.user_id, r.created_at \
           FROM post_reactions r JOIN posts p ON p.id = r.post_id \
           WHERE r.created_at > now() - interval '14 days' AND r.user_id <> p.user_id \
           UNION ALL \
           SELECT c.user_id, 'reaction', 'reaction:comment:' || c.id, c.post_id, c.id, r.user_id, r.created_at \
           FROM comment_reactions r JOIN comments c ON c.id = r.comment_id \
           WHERE r.created_at > now() - interval '14 days' AND r.user_id <> c.user_id \
           UNION ALL \
           SELECT p.user_id, 'comment', 'comment:' || p.id, p.id, NULL, c.user_id, c.created_at \
           FROM comments c JOIN posts p ON p.id = c.post_id \
           WHERE c.parent_id IS NULL AND c.created_at > now() - interval '14 days' AND c.user_id <> p.user_id \
           UNION ALL \
           SELECT t.user_id, 'reply', 'reply:' || t.id, t.post_id, t.id, c.user_id, c.created_at \
           FROM comments c JOIN comments t ON t.id = c.parent_id \
           WHERE c.created_at > now() - interval '14 days' AND c.user_id <> t.user_id) "
    };
}

pub async fn seed() -> laravel::Result<Report> {
    let connection = db::default_connection_for::<Postgres>()?;
    for statement in [
        "TRUNCATE notifications, notification_actors, notification_mutes RESTART IDENTITY",
        concat!(
            events!(),
            "INSERT INTO notifications (user_id, kind, group_key, post_id, comment_id, seq, read_at, created_at, updated_at) \
             SELECT user_id, kind, group_key, post_id, comment_id, \
                    row_number() OVER (ORDER BY max(at), user_id, group_key), \
                    CASE WHEN max(at) < now() - interval '2 days' THEN max(at) + interval '1 hour' END, \
                    min(at), max(at) \
             FROM events GROUP BY user_id, kind, group_key, post_id, comment_id"
        ),
        "SELECT setval('notifications_seq', greatest((SELECT max(seq) FROM notifications), 1))",
        concat!(
            events!(),
            "INSERT INTO notification_actors (notification_id, actor_id, created_at) \
             SELECT n.id, e.actor_id, max(e.at) FROM events e \
             JOIN notifications n ON n.user_id = e.user_id AND n.group_key = e.group_key \
             GROUP BY n.id, e.actor_id"
        ),
    ] {
        connection.query(statement).statement().await?;
    }

    let counts = db::query!("SELECT count(*), count(*) FILTER (WHERE read_at IS NULL) FROM notifications")
        .select()
        .await?;
    let row = counts.first().ok_or_else(|| laravel::abort(500))?;

    Ok(Report {
        groups: row.try_get::<i64>(0)? as u64,
        unread: row.try_get::<i64>(1)? as u64,
    })
}
