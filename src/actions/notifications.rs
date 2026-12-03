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
use crate::events::signals::Signal;
use crate::models::User;

pub const PAGE: i64 = 20;
/// The badge counts this many at most and shows "99+" beyond, so a fan back from a month away
/// costs the same as everyone else.
pub const MAX_UNREAD: i64 = 100;
/// What a fan can turn off in Settings. The database checks the same list.
pub const KINDS: [&str; 11] = [
    "follow",
    "reaction",
    "comment",
    "reply",
    "mention",
    "oshi_birthday",
    "message",
    "group_added",
    // Track C (community)
    "club",
    "page",
    "event",
];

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
    /// A message, or a request, in a conversation the recipient is in (track D). One group per
    /// conversation; it never carries the text.
    Message { conversation_id: i64 },
    /// The recipient was added or invited to a group (track D).
    GroupAdded { conversation_id: i64 },
}

impl About {
    fn kind(self) -> &'static str {
        match self {
            About::Follow => "follow",
            About::PostReaction { .. } | About::CommentReaction { .. } => "reaction",
            About::Comment { .. } => "comment",
            About::Reply { .. } => "reply",
            About::PostMention { .. } | About::CommentMention { .. } => "mention",
            About::Message { .. } => "message",
            About::GroupAdded { .. } => "group_added",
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
            About::Message { conversation_id } => format!("message:{conversation_id}"),
            About::GroupAdded { conversation_id } => format!("group_added:{conversation_id}"),
        }
    }

    /// The post and comment the group is about.
    fn subject(self) -> (Option<i64>, Option<i64>) {
        match self {
            About::Follow | About::Message { .. } | About::GroupAdded { .. } => (None, None),
            About::PostReaction { post_id } | About::Comment { post_id } | About::PostMention { post_id } => {
                (Some(post_id), None)
            }
            About::CommentReaction { post_id, comment_id } | About::CommentMention { post_id, comment_id } => {
                (Some(post_id), Some(comment_id))
            }
            About::Reply { post_id, thread_id } => (Some(post_id), Some(thread_id)),
        }
    }

    /// The conversation the group is about, for messages.
    fn conversation(self) -> Option<i64> {
        match self {
            About::Message { conversation_id } | About::GroupAdded { conversation_id } => Some(conversation_id),
            _ => None,
        }
    }
}

/// Tells fan `recipient_id` that `actor` did something. This is the one way in: follows,
/// reactions, comments, replies and mentions all come through here, and so should anything new
/// (docs/14 says how to add a kind).
///
/// Nobody hears about their own doing. A fan who already appears in the unread group changes
/// nothing, so taking a reaction back and giving it again can't push a group to the top over and
/// over. A kind the recipient turned off is never stored, and neither is anything from a fan the
/// recipient muted or a block stands between (track B).
pub async fn notify(recipient_id: i64, actor: &User, about: About) -> laravel::Result<()> {
    notify_all(&[recipient_id], actor, about).await
}

/// `notify` for several recipients in one statement, such as everyone in a group a message
/// reaches. Recipients are taken in id order, so two writers locking the same groups never
/// deadlock.
pub async fn notify_all(recipients: &[i64], actor: &User, about: About) -> laravel::Result<()> {
    let recipients: Vec<i64> = recipients.iter().copied().filter(|id| *id != actor.id).collect();
    if recipients.is_empty() {
        return Ok(());
    }

    let list = recipients.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let (actor_id, kind, key) = (actor.id, about.kind(), about.group_key());
    let (post_id, comment_id) = about.subject();
    let conversation_id = about.conversation();

    // One statement settles it for everyone: open each group or move it to the top, unless this
    // fan is already in it, the kind is off, or the recipient blocked, was blocked by or muted the
    // actor. The partial unique index means two events at once share a group. The wall clock, not
    // the transaction's, orders who joined last even when several join inside one transaction.
    let told = db::query!(
        "WITH targets AS ( \
           SELECT t.user_id FROM unnest(string_to_array({list}, ',')::bigint[]) AS t(user_id) \
           WHERE NOT EXISTS (SELECT 1 FROM notifications n JOIN notification_actors a ON a.notification_id = n.id \
                             WHERE n.user_id = t.user_id AND n.group_key = {key} AND n.read_at IS NULL \
                               AND a.actor_id = {actor_id}) \
             AND NOT EXISTS (SELECT 1 FROM notification_mutes m WHERE m.user_id = t.user_id AND m.kind = {kind}) \
             AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = t.user_id AND b.blocked_id = {actor_id}) \
             AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = {actor_id} AND b.blocked_id = t.user_id) \
             AND NOT EXISTS (SELECT 1 FROM mutes m WHERE m.muter_id = t.user_id AND m.muted_id = {actor_id}) \
           ORDER BY t.user_id), \
         grouped AS ( \
           INSERT INTO notifications (user_id, kind, group_key, post_id, comment_id, conversation_id, created_at, updated_at) \
           SELECT user_id, {kind}, {key}, {post_id}, {comment_id}, {conversation_id}, now(), now() FROM targets \
           ON CONFLICT (user_id, group_key) WHERE read_at IS NULL \
           DO UPDATE SET seq = nextval('notifications_seq'), updated_at = now() \
           RETURNING id, user_id), \
         joined AS ( \
           INSERT INTO notification_actors (notification_id, actor_id, created_at) \
           SELECT id, {actor_id}, clock_timestamp() FROM grouped \
           ON CONFLICT (notification_id, actor_id) DO NOTHING) \
         SELECT user_id FROM grouped ORDER BY user_id"
    )
    .select_as::<i64>()
    .await?;

    ring(told).await
}

/// Track D: the bell on these fans' open pages asks for its count again. It carries nothing, and
/// it's best-effort: once the write has committed, a signal that can't be queued is logged rather
/// than failing a follow or a reaction that already happened. Phone push (Firebase) waits for the
/// owner's decision.
async fn ring(fans: Vec<i64>) -> laravel::Result<()> {
    if fans.is_empty() {
        return Ok(());
    }
    db::after_commit(async move || {
        if let Err(error) = Signal::new("notifications.changed", fans.clone(), serde_json::json!({}))
            .dispatch()
            .await
        {
            tracing::warn!("The bell's signal wasn't sent: {error}");
        }

        Ok(())
    })
    .await
}

/// Track C: news about a club, a page or an event. None has an actor: a club's or page's event
/// speaks as the club or page, and staff answer verifications, so the bell never names who is
/// behind it. The subject travels with it, so the list can check the fan may still see it.
#[derive(Clone, Copy, Debug)]
pub enum News {
    /// Someone asked to join a club the recipient owns or moderates.
    ClubRequest { club_id: i64 },
    /// The recipient's request to join was approved.
    ClubJoined { club_id: i64 },
    /// The recipient can now post as the page.
    PageManager { page_id: i64 },
    /// Staff answered the page's request to be verified.
    PageVerification { page_id: i64, approved: bool },
    /// An event the recipient answered has a new time.
    EventMoved { event_id: i64 },
    /// An event the recipient answered is off.
    EventCancelled { event_id: i64 },
}

impl News {
    fn kind(self) -> &'static str {
        match self {
            News::ClubRequest { .. } | News::ClubJoined { .. } => "club",
            News::PageManager { .. } | News::PageVerification { .. } => "page",
            News::EventMoved { .. } | News::EventCancelled { .. } => "event",
        }
    }

    fn group_key(self) -> String {
        match self {
            News::ClubRequest { club_id } => format!("club_request:{club_id}"),
            News::ClubJoined { club_id } => format!("club_joined:{club_id}"),
            News::PageManager { page_id } => format!("page_manager:{page_id}"),
            News::PageVerification {
                page_id,
                approved: true,
            } => format!("page_verified:{page_id}"),
            News::PageVerification {
                page_id,
                approved: false,
            } => format!("page_declined:{page_id}"),
            News::EventMoved { event_id } => format!("event_moved:{event_id}"),
            News::EventCancelled { event_id } => format!("event_cancelled:{event_id}"),
        }
    }

    /// The club, page and event it's about.
    fn subject(self) -> (Option<i64>, Option<i64>, Option<i64>) {
        match self {
            News::ClubRequest { club_id } | News::ClubJoined { club_id } => (Some(club_id), None, None),
            News::PageManager { page_id } | News::PageVerification { page_id, .. } => (None, Some(page_id), None),
            News::EventMoved { event_id } | News::EventCancelled { event_id } => (None, None, Some(event_id)),
        }
    }
}

/// Track C: tells these fans the news, in one statement, inside the caller's transaction. Like
/// `notify`, a kind the recipient turned off is never stored, banned fans hear nothing, and news
/// that arrives again while unread moves its group to the top instead of adding another.
pub async fn tell(recipients: &[i64], news: News) -> laravel::Result<()> {
    if recipients.is_empty() {
        return Ok(());
    }
    let mut recipients = recipients.to_vec();
    recipients.sort_unstable();
    recipients.dedup();
    let list = recipients.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let (kind, key) = (news.kind(), news.group_key());
    let (club_id, page_id, event_id) = news.subject();

    let told = db::query!(
        "INSERT INTO notifications (user_id, kind, group_key, club_id, page_id, event_id, created_at, updated_at) \
         SELECT u.id, {kind}, {key}, {club_id}, {page_id}, {event_id}, now(), now() \
         FROM users u WHERE u.id = ANY(string_to_array({list}, ',')::bigint[]) AND u.banned_at IS NULL \
           AND NOT EXISTS (SELECT 1 FROM notification_mutes m WHERE m.user_id = u.id AND m.kind = {kind}) \
         ORDER BY u.id \
         ON CONFLICT (user_id, group_key) WHERE read_at IS NULL \
         DO UPDATE SET seq = nextval('notifications_seq'), updated_at = now() \
         RETURNING user_id"
    )
    .select_as::<i64>()
    .await?;

    ring(told).await
}

/// Track C: web reminders for events, a day and an hour before, to fans who answered and kept
/// reminders on, as the app schedules its own (`events::reminders`). Safe to run every few
/// minutes: each reminder is told once per start time, even after it's read, and a moved event's
/// start again. An event that starts within the hour gets only the hour's. `now` is the app's
/// clock in UTC, as the event columns are. Returns how many were told.
pub async fn event_reminders(now: Timestamp) -> laravel::Result<u64> {
    let hour = now + laravel::time::SignedDuration::from_hours(1);
    let day = now + laravel::time::SignedDuration::from_hours(24);
    let told = db::query!(
        "INSERT INTO notifications (user_id, kind, group_key, event_id, created_at, updated_at) \
         SELECT r.user_id, 'event', 'event_reminder:' || e.id || ':' || w.kind || ':' \
                    || extract(epoch FROM e.starts_at)::bigint, e.id, now(), now() \
         FROM events e JOIN event_rsvps r ON r.event_id = e.id AND r.remind \
         JOIN users u ON u.id = r.user_id AND u.banned_at IS NULL \
         CROSS JOIN LATERAL (SELECT CASE WHEN e.starts_at <= {hour} THEN 'hour_before' ELSE 'day_before' END AS kind) w \
         WHERE e.starts_at > {now} AND e.starts_at <= {day} AND e.cancelled_at IS NULL AND e.suspended_at IS NULL \
           AND NOT EXISTS (SELECT 1 FROM notification_mutes m WHERE m.user_id = r.user_id AND m.kind = 'event') \
           AND NOT EXISTS (SELECT 1 FROM notifications n WHERE n.user_id = r.user_id \
               AND n.group_key = 'event_reminder:' || e.id || ':' || w.kind || ':' || extract(epoch FROM e.starts_at)::bigint) \
         ON CONFLICT DO NOTHING \
         RETURNING user_id"
    )
    .select_as::<i64>()
    .await?;
    let count = told.len() as u64;
    ring(told).await?;

    Ok(count)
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
    /// Track D: the conversation a message or group notification is about. Never its name or text.
    pub conversation: Option<ConversationLink>,
    /// Where the website opens it.
    pub url: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConversationLink {
    pub id: i64,
    pub group: bool,
    /// The recipient hasn't accepted yet: a message request, or an invitation to a group.
    pub request: bool,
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
    conversation_id: Option<i64>,
    conversation_kind: Option<String>,
    member_status: Option<String>,
    group_key: String,
    club_slug: Option<String>,
    club_name: Option<String>,
    page_slug: Option<String>,
    page_name: Option<String>,
    event_id: Option<i64>,
    event_title: Option<String>,
}

/// A page of the fan's notifications, the latest activity first. Groups whose post or comment
/// staff removed, whose every fan was banned, blocked either way or muted (track B), or whose
/// conversation the fan has left, are skipped before the LIMIT. So is one the fan couldn't open:
/// its post's author, or its comment's or thread's, is banned or a block stands between them, or
/// (track C) its post is in a private club the fan isn't in now, or a suspended club or page. A
/// page's post speaks as the page, so a block of the fan who wrote it doesn't hide it. `unread`
/// counts by the same rules; change the two together.
pub async fn page(fan: &User, before: Option<i64>) -> laravel::Result<Notifications> {
    let (user_id, before, limit) = (fan.id, before.unwrap_or(i64::MAX), PAGE + 1);
    let rows = db::query!(
        "SELECT n.id, n.kind, n.seq, n.read_at IS NOT NULL AS read, n.updated_at AS at, n.post_id, n.comment_id, \
           (SELECT count(*) FROM notification_actors a JOIN users u ON u.id = a.actor_id \
            WHERE a.notification_id = n.id AND u.banned_at IS NULL \
              AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = {user_id} AND b.blocked_id = a.actor_id) \
              AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = a.actor_id AND b.blocked_id = {user_id}) \
              AND NOT EXISTS (SELECT 1 FROM mutes m WHERE m.muter_id = {user_id} AND m.muted_id = a.actor_id)) AS actors, \
           actor.name AS actor_name, actor.handle AS actor_handle, actor.avatar_path AS actor_avatar, \
           actor.verified AS actor_verified, \
           CASE WHEN n.kind = 'mention' THEN NULL \
                WHEN n.comment_id IS NOT NULL THEN (SELECT left(c.body, 140) FROM comments c WHERE c.id = n.comment_id) \
                ELSE (SELECT left(p.body, 140) FROM posts p WHERE p.id = n.post_id) END AS excerpt, \
           ch.slug AS character_slug, ch.name AS character_name, ch.image_url AS character_image, \
           n.conversation_id, cv.kind AS conversation_kind, cm.status AS member_status, \
           n.group_key, nclub.slug AS club_slug, nclub.name AS club_name, npage.slug AS page_slug, \
           npage.name AS page_name, n.event_id, nevent.title AS event_title \
         FROM notifications n \
         LEFT JOIN LATERAL ( \
           SELECT u.name, u.handle, u.avatar_path, u.verified_at IS NOT NULL AS verified \
           FROM notification_actors a JOIN users u ON u.id = a.actor_id \
           WHERE a.notification_id = n.id AND u.banned_at IS NULL \
             AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = {user_id} AND b.blocked_id = a.actor_id) \
             AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = a.actor_id AND b.blocked_id = {user_id}) \
             AND NOT EXISTS (SELECT 1 FROM mutes m WHERE m.muter_id = {user_id} AND m.muted_id = a.actor_id) \
           ORDER BY a.created_at DESC LIMIT 1) actor ON true \
         LEFT JOIN characters ch ON ch.id = n.character_id \
         LEFT JOIN conversations cv ON cv.id = n.conversation_id \
         LEFT JOIN conversation_members cm ON cm.conversation_id = n.conversation_id AND cm.user_id = n.user_id \
         LEFT JOIN clubs nclub ON nclub.id = n.club_id \
         LEFT JOIN pages npage ON npage.id = n.page_id \
         LEFT JOIN events nevent ON nevent.id = n.event_id \
         WHERE n.user_id = {user_id} AND n.seq < {before} \
           AND (n.kind IN ('oshi_birthday', 'club', 'page', 'event') OR actor.handle IS NOT NULL) \
           AND (n.post_id IS NULL OR EXISTS (SELECT 1 FROM posts p JOIN users pu ON pu.id = p.user_id \
                WHERE p.id = n.post_id AND p.removed_at IS NULL AND pu.banned_at IS NULL \
                AND (p.page_id IS NOT NULL OR NOT EXISTS (SELECT 1 FROM blocks b \
                    WHERE (b.blocker_id = n.user_id AND b.blocked_id = p.user_id) \
                       OR (b.blocker_id = p.user_id AND b.blocked_id = n.user_id))) \
                AND (p.club_id IS NULL OR EXISTS (SELECT 1 FROM clubs pc WHERE pc.id = p.club_id \
                    AND pc.suspended_at IS NULL AND (pc.visibility = 'public' OR EXISTS (SELECT 1 FROM club_members pm \
                    WHERE pm.club_id = pc.id AND pm.user_id = n.user_id)))) \
                AND (p.page_id IS NULL OR EXISTS (SELECT 1 FROM pages pp WHERE pp.id = p.page_id \
                    AND pp.suspended_at IS NULL)))) \
           AND (n.comment_id IS NULL OR EXISTS (SELECT 1 FROM comments c JOIN users cu ON cu.id = c.user_id \
                LEFT JOIN comments t ON t.id = c.parent_id LEFT JOIN users tu ON tu.id = t.user_id \
                WHERE c.id = n.comment_id AND c.removed_at IS NULL AND cu.banned_at IS NULL \
                AND (c.parent_id IS NULL OR (t.removed_at IS NULL AND tu.banned_at IS NULL)) \
                AND NOT EXISTS (SELECT 1 FROM blocks b \
                    WHERE (b.blocker_id = n.user_id AND b.blocked_id IN (c.user_id, t.user_id)) \
                       OR (b.blocked_id = n.user_id AND b.blocker_id IN (c.user_id, t.user_id))))) \
           AND (n.conversation_id IS NULL OR cm.status IN ('active', 'request')) \
           AND (n.club_id IS NULL OR EXISTS (SELECT 1 FROM clubs sc JOIN club_members sm ON sm.club_id = sc.id \
                AND sm.user_id = n.user_id WHERE sc.id = n.club_id AND sc.suspended_at IS NULL \
                AND (n.group_key NOT LIKE 'club_request:%' OR sm.role IN ('owner', 'moderator')))) \
           AND (n.page_id IS NULL OR EXISTS (SELECT 1 FROM pages sp JOIN page_managers spm ON spm.page_id = sp.id \
                AND spm.user_id = n.user_id WHERE sp.id = n.page_id AND sp.suspended_at IS NULL)) \
           AND (n.event_id IS NULL OR EXISTS (SELECT 1 FROM events se LEFT JOIN clubs sec ON sec.id = se.club_id \
                LEFT JOIN pages sep ON sep.id = se.page_id WHERE se.id = n.event_id AND se.suspended_at IS NULL \
                AND (sec.id IS NULL OR (sec.suspended_at IS NULL AND (sec.visibility = 'public' OR EXISTS ( \
                    SELECT 1 FROM club_members sem WHERE sem.club_id = sec.id AND sem.user_id = n.user_id)))) \
                AND (sep.id IS NULL OR sep.suspended_at IS NULL))) \
         ORDER BY n.seq DESC LIMIT {limit}"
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
    let news = news_line(&row);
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
    let conversation = row.conversation_id.map(|id| ConversationLink {
        id,
        group: row.conversation_kind.as_deref() == Some("group"),
        request: row.member_status.as_deref() == Some("request"),
    });
    let others = (row.actors - 1).max(0);
    let url = match (&character, &conversation, row.post_id, &news) {
        (Some(character), _, _, _) => format!("/characters/{}", character.slug),
        (None, Some(conversation), _, _) => format!("/messages/{}", conversation.id),
        (None, None, Some(post_id), _) => format!("/p/{post_id}"),
        (None, None, None, Some((_, url))) => url.clone(),
        (None, None, None, None) => format!("/@{own_handle}/followers"),
    };

    Notification {
        summary: match news {
            Some((line, _)) => line,
            None => summary(
                &row.kind,
                actor.as_ref(),
                others,
                row.comment_id.is_some(),
                character.as_ref(),
                conversation.as_ref(),
            ),
        },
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
        conversation,
        url,
    }
}

/// Track C: the line and the address for news about a club, a page or an event.
fn news_line(row: &Row) -> Option<(String, String)> {
    let what = row.group_key.split(':').next().unwrap_or_default();
    let club = row.club_slug.as_ref().zip(row.club_name.as_ref());
    let page = row.page_slug.as_ref().zip(row.page_name.as_ref());
    let event = row.event_id.zip(row.event_title.as_ref());
    let reminder = row.group_key.split(':').nth(2).unwrap_or_default();

    Some(match (what, club, page, event) {
        ("club_request", Some((slug, name)), _, _) => {
            (format!("New requests to join {name}"), format!("/clubs/{slug}/manage"))
        }
        ("club_joined", Some((slug, name)), _, _) => (format!("You're in {name}"), format!("/clubs/{slug}")),
        ("page_manager", _, Some((slug, name)), _) => (format!("You can now post as {name}"), format!("/pages/{slug}")),
        ("page_verified", _, Some((slug, name)), _) => (format!("{name} is verified"), format!("/pages/{slug}")),
        ("page_declined", _, Some((slug, name)), _) => (
            format!("{name}'s verification request wasn't approved"),
            format!("/pages/{slug}"),
        ),
        ("event_moved", _, _, Some((id, title))) => (format!("{title} has a new time"), format!("/events/{id}")),
        ("event_cancelled", _, _, Some((id, title))) => (format!("{title} is cancelled"), format!("/events/{id}")),
        ("event_reminder", _, _, Some((id, title))) => (
            match reminder {
                "hour_before" => format!("{title} starts within the hour"),
                _ => format!("{title} starts within a day"),
            },
            format!("/events/{id}"),
        ),
        _ => return None,
    })
}

fn summary(
    kind: &str,
    actor: Option<&Author>,
    others: i64,
    on_comment: bool,
    character: Option<&CharacterLink>,
    conversation: Option<&ConversationLink>,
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
        "message" => match conversation {
            Some(ConversationLink {
                request: true,
                group: false,
                ..
            }) => format!("{who} wants to message you"),
            Some(ConversationLink { group: true, .. }) => format!("{who} wrote in a group chat"),
            _ => format!("{who} sent you a message"),
        },
        "group_added" => match conversation {
            Some(ConversationLink { request: true, .. }) => format!("{who} invited you to a group chat"),
            _ => format!("{who} added you to a group chat"),
        },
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
             AND (n.kind IN ('oshi_birthday', 'club', 'page', 'event') OR EXISTS ( \
                   SELECT 1 FROM notification_actors a JOIN users u ON u.id = a.actor_id \
                   WHERE a.notification_id = n.id AND u.banned_at IS NULL \
                     AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = {user_id} AND b.blocked_id = a.actor_id) \
                     AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = a.actor_id AND b.blocked_id = {user_id}) \
                     AND NOT EXISTS (SELECT 1 FROM mutes m WHERE m.muter_id = {user_id} AND m.muted_id = a.actor_id))) \
             AND (n.post_id IS NULL OR EXISTS (SELECT 1 FROM posts p JOIN users pu ON pu.id = p.user_id \
                  WHERE p.id = n.post_id AND p.removed_at IS NULL AND pu.banned_at IS NULL \
                  AND (p.page_id IS NOT NULL OR NOT EXISTS (SELECT 1 FROM blocks b \
                      WHERE (b.blocker_id = n.user_id AND b.blocked_id = p.user_id) \
                         OR (b.blocker_id = p.user_id AND b.blocked_id = n.user_id))) \
                  AND (p.club_id IS NULL OR EXISTS (SELECT 1 FROM clubs pc WHERE pc.id = p.club_id \
                      AND pc.suspended_at IS NULL AND (pc.visibility = 'public' OR EXISTS (SELECT 1 FROM club_members pm \
                      WHERE pm.club_id = pc.id AND pm.user_id = n.user_id)))) \
                  AND (p.page_id IS NULL OR EXISTS (SELECT 1 FROM pages pp WHERE pp.id = p.page_id \
                      AND pp.suspended_at IS NULL)))) \
             AND (n.comment_id IS NULL OR EXISTS (SELECT 1 FROM comments c JOIN users cu ON cu.id = c.user_id \
                  LEFT JOIN comments t ON t.id = c.parent_id LEFT JOIN users tu ON tu.id = t.user_id \
                  WHERE c.id = n.comment_id AND c.removed_at IS NULL AND cu.banned_at IS NULL \
                  AND (c.parent_id IS NULL OR (t.removed_at IS NULL AND tu.banned_at IS NULL)) \
                  AND NOT EXISTS (SELECT 1 FROM blocks b \
                      WHERE (b.blocker_id = n.user_id AND b.blocked_id IN (c.user_id, t.user_id)) \
                         OR (b.blocked_id = n.user_id AND b.blocker_id IN (c.user_id, t.user_id))))) \
             AND (n.conversation_id IS NULL OR EXISTS (SELECT 1 FROM conversation_members cm \
                   WHERE cm.conversation_id = n.conversation_id AND cm.user_id = n.user_id \
                     AND cm.status IN ('active', 'request'))) \
             AND (n.club_id IS NULL OR EXISTS (SELECT 1 FROM clubs sc JOIN club_members sm ON sm.club_id = sc.id \
                  AND sm.user_id = n.user_id WHERE sc.id = n.club_id AND sc.suspended_at IS NULL \
                  AND (n.group_key NOT LIKE 'club_request:%' OR sm.role IN ('owner', 'moderator')))) \
             AND (n.page_id IS NULL OR EXISTS (SELECT 1 FROM pages sp JOIN page_managers spm ON spm.page_id = sp.id \
                  AND spm.user_id = n.user_id WHERE sp.id = n.page_id AND sp.suspended_at IS NULL)) \
             AND (n.event_id IS NULL OR EXISTS (SELECT 1 FROM events se LEFT JOIN clubs sec ON sec.id = se.club_id \
                  LEFT JOIN pages sep ON sep.id = se.page_id WHERE se.id = n.event_id AND se.suspended_at IS NULL \
                  AND (sec.id IS NULL OR (sec.suspended_at IS NULL AND (sec.visibility = 'public' OR EXISTS ( \
                      SELECT 1 FROM club_members sem WHERE sem.club_id = sec.id AND sem.user_id = n.user_id)))) \
                  AND (sep.id IS NULL OR sep.suspended_at IS NULL))) \
           LIMIT {max}) unread"
    )
    .scalar::<i64>()
    .await?;

    Ok(count.unwrap_or(0))
}

/// Marks the fan's notifications about one conversation read (its messages, and being added to
/// it) once they've read it there (track D), so the bell doesn't repeat what the Messages badge
/// already cleared.
pub async fn read_conversation(user_id: i64, conversation_id: i64) -> laravel::Result<u64> {
    let read = db::query!(
        "UPDATE notifications SET read_at = now() \
         WHERE conversation_id = {conversation_id} AND user_id = {user_id} AND read_at IS NULL"
    )
    .update()
    .await?;
    if read > 0 {
        ring(vec![user_id]).await?;
    }

    Ok(read)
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
        one_of(
            "follow",
            "reaction",
            "comment",
            "reply",
            "mention",
            "oshi_birthday",
            "message",
            "group_added",
            "club",
            "page",
            "event"
        )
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
