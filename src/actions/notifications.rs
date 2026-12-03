//! Notifications: what happened to a fan's posts, comments and follows while they were away,
//! grouped so twenty reactions read as one line (docs/14).
//!
//! Everything that notifies calls `notify` inside its own transaction, so a write that rolls back
//! leaves no notification behind. Who sees what is settled when the list is read: a group whose
//! post or comment staff removed, or whose every actor was banned, drops out of the list and the
//! unread count together.

use laravel::db;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::actions::posts::Author;
use crate::models::User;

pub const PAGE: i64 = 20;
/// The badge counts this many at most and shows "99+" beyond, so a fan back from a month away
/// costs the same as everyone else.
pub const MAX_UNREAD: i64 = 100;
/// What a fan can turn off in Settings. The database checks the same list.
pub const KINDS: [&str; 6] = ["follow", "reaction", "comment", "reply", "mention", "oshi_birthday"];

/// What happened. The kind and its subject travel together, so a caller can't pair a reaction
/// with a follow's subject.
#[derive(Clone, Copy, Debug)]
pub enum About {
    /// The recipient gained a follower.
    Follow,
    /// A reaction on the recipient's post.
    PostReaction { post_id: i64 },
    /// A reaction on the recipient's comment.
    CommentReaction { post_id: i64, comment_id: i64 },
    /// A comment on the recipient's post.
    Comment { post_id: i64 },
    /// A reply in a thread the recipient started.
    Reply { post_id: i64, thread_id: i64 },
    /// The recipient was mentioned in a post.
    PostMention { post_id: i64 },
    /// The recipient was mentioned in a comment.
    CommentMention { post_id: i64, comment_id: i64 },
}

impl About {
    fn kind(self) -> &'static str {
        match self {
            About::Follow => "follow",
            About::PostReaction { .. } | About::CommentReaction { .. } => "reaction",
            About::Comment { .. } => "comment",
            About::Reply { .. } => "reply",
            About::PostMention { .. } | About::CommentMention { .. } => "mention",
        }
    }

    /// Events with the same key join one group while it's unread.
    fn group_key(self) -> String {
        match self {
            About::Follow => "follow".to_owned(),
            About::PostReaction { post_id } => format!("reaction:post:{post_id}"),
            About::CommentReaction { comment_id, .. } => format!("reaction:comment:{comment_id}"),
            About::Comment { post_id } => format!("comment:{post_id}"),
            About::Reply { thread_id, .. } => format!("reply:{thread_id}"),
            About::PostMention { post_id } => format!("mention:post:{post_id}"),
            About::CommentMention { comment_id, .. } => format!("mention:comment:{comment_id}"),
        }
    }

    /// The post and comment the group is about.
    fn subject(self) -> (Option<i64>, Option<i64>) {
        match self {
            About::Follow => (None, None),
            About::PostReaction { post_id } | About::Comment { post_id } | About::PostMention { post_id } => {
                (Some(post_id), None)
            }
            About::CommentReaction { post_id, comment_id } | About::CommentMention { post_id, comment_id } => {
                (Some(post_id), Some(comment_id))
            }
            About::Reply { post_id, thread_id } => (Some(post_id), Some(thread_id)),
        }
    }
}

/// Tells fan `recipient_id` that `actor` did something. This is the one way in: follows,
/// reactions, comments, replies and mentions all come through here, and so should anything new
/// (docs/14 says how to add a kind).
///
/// Nobody hears about their own doing. A fan who already appears in the unread group changes
/// nothing, so taking a reaction back and giving it again can't push a group to the top over and
/// over. A kind the recipient turned off is never stored.
pub async fn notify(recipient_id: i64, actor: &User, about: About) -> laravel::Result<()> {
    if recipient_id == actor.id {
        return Ok(());
    }

    let (actor_id, kind, key) = (actor.id, about.kind(), about.group_key());
    let (post_id, comment_id) = about.subject();

    // One statement settles it: open the group or move it to the top, unless this fan is already
    // in it or the kind is muted. The partial unique index means two events at once share a group.
    let group = db::query!(
        "WITH known AS ( \
           SELECT 1 FROM notifications n JOIN notification_actors a ON a.notification_id = n.id \
           WHERE n.user_id = {recipient_id} AND n.group_key = {key} AND n.read_at IS NULL AND a.actor_id = {actor_id}) \
         INSERT INTO notifications (user_id, kind, group_key, post_id, comment_id, created_at, updated_at) \
         SELECT {recipient_id}, {kind}, {key}, {post_id}, {comment_id}, now(), now() \
         WHERE NOT EXISTS (SELECT 1 FROM known) \
           AND NOT EXISTS (SELECT 1 FROM notification_mutes m WHERE m.user_id = {recipient_id} AND m.kind = {kind}) \
         ON CONFLICT (user_id, group_key) WHERE read_at IS NULL \
         DO UPDATE SET seq = nextval('notifications_seq'), updated_at = now() \
         RETURNING id" // track B: skip when the recipient has blocked or muted the actor (one more NOT EXISTS).
    )
    .scalar::<i64>()
    .await?;

    if let Some(id) = group {
        // The wall clock, not the transaction's: it orders who joined last even when several
        // fans join inside one long transaction.
        db::query!(
            "INSERT INTO notification_actors (notification_id, actor_id, created_at) \
             VALUES ({id}, {actor_id}, clock_timestamp()) ON CONFLICT (notification_id, actor_id) DO NOTHING"
        )
        .statement()
        .await?;
        // track D: tell the recipient's private channel that their unread count changed. Phone
        // push (Firebase) waits for the owner's decision.
    }

    Ok(())
}

/// Tells every fan whose 推し was born today (in Japan, with 29 February kept on the 28th in
/// common years) about it. Safe to run every hour: a fan hears once per birthday, even after
/// reading it. Returns how many fans were told.
pub async fn oshi_birthdays(today: Date) -> laravel::Result<u64> {
    let (month, day, year) = (i16::from(today.month()), i16::from(today.day()), today.year());
    let leap_day = month == 2 && day == 28 && !today.in_leap_year();

    let told = db::query!(
        "INSERT INTO notifications (user_id, kind, group_key, character_id, created_at, updated_at) \
         SELECT u.id, 'oshi_birthday', 'oshi_birthday:' || c.id || ':' || {year}::int, c.id, now(), now() \
         FROM characters c JOIN users u ON u.oshi_id = c.id \
         WHERE c.birth_month = {month} AND (c.birth_day = {day} OR ({leap_day} AND c.birth_day = 29)) \
           AND u.banned_at IS NULL \
           AND NOT EXISTS (SELECT 1 FROM notification_mutes m WHERE m.user_id = u.id AND m.kind = 'oshi_birthday') \
           AND NOT EXISTS (SELECT 1 FROM notifications n \
                           WHERE n.user_id = u.id AND n.group_key = 'oshi_birthday:' || c.id || ':' || {year}::int) \
         ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;

    Ok(told.rows_affected())
}

/// One line in a fan's notifications.
#[derive(Clone, Debug, Serialize)]
pub struct Notification {
    pub id: i64,
    pub kind: String,
    pub read: bool,
    /// When the group last gained someone.
    pub at: Timestamp,
    /// The latest fan in the group; `null` for a birthday.
    pub actor: Option<Author>,
    /// How many fans besides `actor`.
    pub others: i64,
    /// The line in plain English, for clients that don't build their own.
    pub summary: String,
    /// The recipient's own words the group is about (their post or comment). Never anyone else's:
    /// a mention or a comment could give away an episode the recipient hasn't seen.
    pub excerpt: Option<String>,
    pub post_id: Option<i64>,
    pub comment_id: Option<i64>,
    pub character: Option<CharacterLink>,
    /// Where the website opens it.
    pub url: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct CharacterLink {
    pub slug: String,
    pub name: String,
    pub image_url: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Notifications {
    pub notifications: Vec<Notification>,
    /// The cursor for the next page, or `null` at the end.
    pub next: Option<i64>,
}

#[derive(db::FromRow)]
struct Row {
    id: i64,
    kind: String,
    seq: i64,
    read: bool,
    at: Timestamp,
    post_id: Option<i64>,
    comment_id: Option<i64>,
    actors: i64,
    actor_name: Option<String>,
    actor_handle: Option<String>,
    actor_avatar: Option<String>,
    actor_verified: Option<bool>,
    excerpt: Option<String>,
    character_slug: Option<String>,
    character_name: Option<String>,
    character_image: Option<String>,
}

/// A page of the fan's notifications, the latest activity first. Groups whose post or comment
/// staff removed, or whose every fan was banned, are skipped before the LIMIT.
pub async fn page(fan: &User, before: Option<i64>) -> laravel::Result<Notifications> {
    let (user_id, before, limit) = (fan.id, before.unwrap_or(i64::MAX), PAGE + 1);
    let rows = db::query!(
        "SELECT n.id, n.kind, n.seq, n.read_at IS NOT NULL AS read, n.updated_at AS at, n.post_id, n.comment_id, \
           (SELECT count(*) FROM notification_actors a JOIN users u ON u.id = a.actor_id \
            WHERE a.notification_id = n.id AND u.banned_at IS NULL) AS actors, \
           actor.name AS actor_name, actor.handle AS actor_handle, actor.avatar_path AS actor_avatar, \
           actor.verified AS actor_verified, \
           CASE WHEN n.kind = 'mention' THEN NULL \
                WHEN n.comment_id IS NOT NULL THEN (SELECT left(c.body, 140) FROM comments c WHERE c.id = n.comment_id) \
                ELSE (SELECT left(p.body, 140) FROM posts p WHERE p.id = n.post_id) END AS excerpt, \
           ch.slug AS character_slug, ch.name AS character_name, ch.image_url AS character_image \
         FROM notifications n \
         LEFT JOIN LATERAL ( \
           SELECT u.name, u.handle, u.avatar_path, u.verified_at IS NOT NULL AS verified \
           FROM notification_actors a JOIN users u ON u.id = a.actor_id \
           WHERE a.notification_id = n.id AND u.banned_at IS NULL \
           ORDER BY a.created_at DESC LIMIT 1) actor ON true \
         LEFT JOIN characters ch ON ch.id = n.character_id \
         WHERE n.user_id = {user_id} AND n.seq < {before} \
           AND (n.kind = 'oshi_birthday' OR actor.handle IS NOT NULL) \
           AND (n.post_id IS NULL OR EXISTS (SELECT 1 FROM posts p WHERE p.id = n.post_id AND p.removed_at IS NULL)) \
           AND (n.comment_id IS NULL OR EXISTS (SELECT 1 FROM comments c WHERE c.id = n.comment_id AND c.removed_at IS NULL)) \
         ORDER BY n.seq DESC LIMIT {limit}"
        // track B: leave out actors the fan blocked or muted, in the LATERAL and in the count.
    )
    .select_as::<Row>()
    .await?;

    let next = (rows.len() as i64 > PAGE).then(|| rows[PAGE as usize - 1].seq);
    let notifications = rows
        .into_iter()
        .take(PAGE as usize)
        .map(|row| card(row, &fan.handle))
        .collect();

    Ok(Notifications { notifications, next })
}

fn card(row: Row, own_handle: &str) -> Notification {
    let actor = row.actor_handle.clone().map(|handle| Author {
        name: row.actor_name.clone().unwrap_or_default(),
        handle,
        avatar_url: row.actor_avatar.as_ref().map(|path| format!("/storage/{path}")),
        verified: row.actor_verified.unwrap_or(false),
    });
    let character = match (row.character_slug, row.character_name) {
        (Some(slug), Some(name)) => Some(CharacterLink {
            slug,
            name,
            image_url: crate::support::artwork::url(&row.character_image),
        }),
        _ => None,
    };
    let others = (row.actors - 1).max(0);
    let url = match (&character, row.post_id) {
        (Some(character), _) => format!("/characters/{}", character.slug),
        (None, Some(post_id)) => format!("/p/{post_id}"),
        (None, None) => format!("/@{own_handle}/followers"),
    };

    Notification {
        summary: summary(
            &row.kind,
            actor.as_ref(),
            others,
            row.comment_id.is_some(),
            character.as_ref(),
        ),
        id: row.id,
        kind: row.kind,
        read: row.read,
        at: row.at,
        actor,
        others,
        excerpt: row.excerpt,
        post_id: row.post_id,
        comment_id: row.comment_id,
        character,
        url,
    }
}

fn summary(
    kind: &str,
    actor: Option<&Author>,
    others: i64,
    on_comment: bool,
    character: Option<&CharacterLink>,
) -> String {
    let who = match (actor, others) {
        (Some(actor), 0) => actor.name.clone(),
        (Some(actor), 1) => format!("{} and 1 other", actor.name),
        (Some(actor), others) => format!("{} and {others} others", actor.name),
        (None, _) => String::new(),
    };
    let thing = if on_comment { "comment" } else { "post" };

    match kind {
        "follow" => format!("{who} followed you"),
        "reaction" => format!("{who} reacted to your {thing}"),
        "comment" => format!("{who} commented on your post"),
        "reply" => format!("{who} replied to your comment"),
        "mention" => format!("{who} mentioned you in a {thing}"),
        _ => match character {
            Some(character) => format!("It's {}'s birthday today", character.name),
            None => "Your 推し has a birthday today".to_owned(),
        },
    }
}

/// How many groups the fan hasn't read, up to `MAX_UNREAD`, by the same rules as the list. Cheap
/// enough for the header on every page and for the app to poll.
pub async fn unread(user_id: i64) -> laravel::Result<i64> {
    let max = MAX_UNREAD;
    let count = db::query!(
        "SELECT count(*) FROM ( \
           SELECT 1 FROM notifications n \
           WHERE n.user_id = {user_id} AND n.read_at IS NULL \
             AND (n.kind = 'oshi_birthday' OR EXISTS ( \
                   SELECT 1 FROM notification_actors a JOIN users u ON u.id = a.actor_id \
                   WHERE a.notification_id = n.id AND u.banned_at IS NULL)) \
             AND (n.post_id IS NULL OR EXISTS (SELECT 1 FROM posts p WHERE p.id = n.post_id AND p.removed_at IS NULL)) \
             AND (n.comment_id IS NULL OR EXISTS (SELECT 1 FROM comments c WHERE c.id = n.comment_id AND c.removed_at IS NULL)) \
           LIMIT {max}) unread"
        // track B: the same block and mute filter as `page`.
    )
    .scalar::<i64>()
    .await?;

    Ok(count.unwrap_or(0))
}

/// Marks everything read. Returns how many groups changed.
pub async fn read_all(fan: &User) -> laravel::Result<u64> {
    let user_id = fan.id;
    db::query!("UPDATE notifications SET read_at = now() WHERE user_id = {user_id} AND read_at IS NULL")
        .update()
        .await
}

/// Marks one of the fan's own notifications read. False when there's no such notification of
/// theirs, which the handlers answer with 404 whether it belongs to someone else or never existed.
pub async fn read_one(fan: &User, id: i64) -> laravel::Result<bool> {
    let user_id = fan.id;
    let found = db::query!(
        "UPDATE notifications SET read_at = coalesce(read_at, now()) WHERE id = {id} AND user_id = {user_id} RETURNING id"
    )
    .scalar::<i64>()
    .await?;

    Ok(found.is_some())
}

/// Whether each kind is on, in Settings order.
#[derive(Clone, Debug, Serialize)]
pub struct Setting {
    pub kind: &'static str,
    pub enabled: bool,
}

pub async fn settings(fan: &User) -> laravel::Result<Vec<Setting>> {
    let user_id = fan.id;
    let muted: Vec<String> = db::query!("SELECT kind FROM notification_mutes WHERE user_id = {user_id}")
        .select()
        .await?
        .iter()
        .map(|row| row.try_get::<String>(0))
        .collect::<laravel::Result<_>>()?;

    Ok(KINDS
        .iter()
        .map(|kind| Setting {
            kind,
            enabled: !muted.iter().any(|muted| muted == kind),
        })
        .collect())
}

/// A change to one kind, from Settings on the website or the app.
#[laravel::input]
#[validate(authenticated)]
pub struct SettingForm {
    #[validate(
        required,
        one_of("follow", "reaction", "comment", "reply", "mention", "oshi_birthday")
    )]
    pub kind: String,
    pub enabled: bool,
}

/// Turns a kind on or off. Notifications already stored stay; new ones of a muted kind are never
/// stored.
pub async fn set(fan: &User, form: &SettingForm) -> laravel::Result<()> {
    let (user_id, kind) = (fan.id, form.kind.as_str());
    if form.enabled {
        db::query!("DELETE FROM notification_mutes WHERE user_id = {user_id} AND kind = {kind}")
            .delete()
            .await?;
    } else {
        db::query!(
            "INSERT INTO notification_mutes (user_id, kind, created_at) VALUES ({user_id}, {kind}, now()) \
             ON CONFLICT DO NOTHING"
        )
        .statement()
        .await?;
    }

    Ok(())
}
