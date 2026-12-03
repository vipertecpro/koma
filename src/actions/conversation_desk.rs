//! What The Desk shows of private conversations: metadata only. Who was in a conversation, when
//! they joined and left, how many messages it holds, and which messages someone reported. Never a
//! group's name and never a body, except a reported message's, one at a time, on purpose, and
//! audited (`read_reported`). See docs/23-messages.md.

use laravel::db;
use laravel::prelude::Request;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::actions::audit;
use crate::models::{Conversation, Message, User};

const PAGE: i64 = 25;

#[derive(Clone, Debug, Serialize)]
pub struct DeskConversation {
    pub id: i64,
    pub kind: String,
    pub members_count: i32,
    pub messages_count: i32,
    pub disappear_after: Option<i32>,
    /// Up to four handles, admins first.
    pub participants: Vec<String>,
    pub reported: i64,
    pub created_at: String,
    pub last_message_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeskConversations {
    pub conversations: Vec<DeskConversation>,
    pub next: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeskMember {
    pub handle: String,
    pub name: String,
    pub role: String,
    pub status: String,
    pub invited_by: Option<String>,
    pub joined_at: String,
    pub accepted_at: Option<String>,
    pub left_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReportedMessage {
    pub id: i64,
    pub author: Option<String>,
    pub sent_at: String,
    pub reports_count: i64,
    pub first_reported_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeskConversationDetail {
    pub conversation: DeskConversation,
    pub created_by: Option<String>,
    pub members: Vec<DeskMember>,
    pub reported: Vec<ReportedMessage>,
}

fn iso(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[derive(db::FromRow)]
struct Row {
    id: i64,
    kind: String,
    members_count: i32,
    messages_count: i32,
    disappear_after: Option<i32>,
    participants: Option<String>,
    reported: i64,
    created_at: Timestamp,
    last_message_at: Option<Timestamp>,
}

impl From<Row> for DeskConversation {
    fn from(row: Row) -> Self {
        DeskConversation {
            id: row.id,
            kind: row.kind,
            members_count: row.members_count,
            messages_count: row.messages_count,
            disappear_after: row.disappear_after,
            participants: row
                .participants
                .map(|list| list.split(',').map(str::to_owned).collect())
                .unwrap_or_default(),
            reported: row.reported,
            created_at: iso(row.created_at),
            last_message_at: row.last_message_at.map(iso),
        }
    }
}

/// Conversations newest first, optionally only those `participant` has been in.
pub async fn list(participant: Option<i64>, before: Option<i64>) -> laravel::Result<DeskConversations> {
    let participant = participant.unwrap_or(0);
    let before = before.unwrap_or(i64::MAX);
    let mut rows = db::query!(
        "SELECT c.id, c.kind, c.members_count, c.messages_count, c.disappear_after, c.created_at, c.last_message_at, \
             (SELECT string_agg(u.handle, ',' ORDER BY (cm.role = 'admin') DESC, cm.joined_at, u.id) FROM ( \
                  SELECT * FROM conversation_members WHERE conversation_id = c.id \
                  ORDER BY (role = 'admin') DESC, joined_at, user_id LIMIT 4) cm \
              JOIN users u ON u.id = cm.user_id) AS participants, \
             (SELECT count(*) FROM reported_messages r JOIN messages msg ON msg.id = r.message_id \
              WHERE msg.conversation_id = c.id) AS reported \
         FROM conversations c \
         WHERE c.id < {before} AND ({participant} = 0 OR EXISTS ( \
             SELECT 1 FROM conversation_members cm WHERE cm.conversation_id = c.id AND cm.user_id = {participant})) \
         ORDER BY c.id DESC LIMIT {PAGE} + 1"
    )
    .select_as::<Row>()
    .await?;
    let next = (rows.len() as i64 > PAGE).then(|| {
        rows.truncate(PAGE as usize);
        rows.last().map_or(0, |row| row.id)
    });

    Ok(DeskConversations {
        conversations: rows.into_iter().map(DeskConversation::from).collect(),
        next,
    })
}

/// One conversation's metadata, recorded in the audit log as looked at by `staff`.
pub async fn detail(
    staff: &User,
    conversation: &Conversation,
    request: &Request,
) -> laravel::Result<DeskConversationDetail> {
    let id = conversation.id;
    let summary = list_one(id).await?;

    #[derive(db::FromRow)]
    struct MemberRow {
        handle: String,
        name: String,
        role: String,
        status: String,
        invited_by: Option<String>,
        joined_at: Timestamp,
        accepted_at: Option<Timestamp>,
        left_at: Option<Timestamp>,
    }
    let members = db::query!(
        "SELECT u.handle, u.name, m.role, m.status, inviter.handle AS invited_by, m.joined_at, m.accepted_at, m.left_at \
         FROM conversation_members m JOIN users u ON u.id = m.user_id \
         LEFT JOIN users inviter ON inviter.id = m.invited_by \
         WHERE m.conversation_id = {id} ORDER BY m.joined_at, u.id"
    )
    .select_as::<MemberRow>()
    .await?
    .into_iter()
    .map(|row| DeskMember {
        handle: row.handle,
        name: row.name,
        role: row.role,
        status: row.status,
        invited_by: row.invited_by,
        joined_at: iso(row.joined_at),
        accepted_at: row.accepted_at.map(iso),
        left_at: row.left_at.map(iso),
    })
    .collect();

    #[derive(db::FromRow)]
    struct ReportRow {
        id: i64,
        author: Option<String>,
        created_at: Timestamp,
        reports_count: i64,
        first_reported_at: Option<Timestamp>,
    }
    let reported = db::query!(
        "SELECT msg.id, u.handle AS author, msg.created_at, r.reports_count, r.first_reported_at \
         FROM reported_messages r JOIN messages msg ON msg.id = r.message_id \
         LEFT JOIN users u ON u.id = msg.user_id \
         WHERE msg.conversation_id = {id} AND msg.kind = 'text' ORDER BY msg.id DESC LIMIT 100"
    )
    .select_as::<ReportRow>()
    .await?
    .into_iter()
    .map(|row| ReportedMessage {
        id: row.id,
        author: row.author,
        sent_at: iso(row.created_at),
        reports_count: row.reports_count,
        first_reported_at: row.first_reported_at.map(iso),
    })
    .collect();

    let creator = conversation.created_by;
    let created_by = match creator {
        Some(creator) => {
            db::query!("SELECT handle FROM users WHERE id = {creator}")
                .scalar::<String>()
                .await?
        }
        None => None,
    };

    db::transaction(async |_| {
        audit::record(
            staff,
            "conversation.viewed",
            ("conversation", id),
            json!({ "kind": conversation.kind }),
            Some(request),
        )
        .await
    })
    .await?;

    Ok(DeskConversationDetail {
        conversation: summary,
        created_by,
        members,
        reported,
    })
}

/// Records that `staff` looked through the conversations list, narrowed to `person` when they
/// were, at the page that starts before `before`.
pub async fn record_listing(
    staff: &User,
    person: Option<&User>,
    before: Option<i64>,
    request: &Request,
) -> laravel::Result<()> {
    let (action, subject) = match person {
        Some(person) => ("conversations.searched", ("user", person.id)),
        None => ("conversations.listed", ("user", staff.id)),
    };

    db::transaction(async |_| audit::record(staff, action, subject, json!({ "before": before }), Some(request)).await)
        .await
}

async fn list_one(id: i64) -> laravel::Result<DeskConversation> {
    let page = list(None, Some(id + 1)).await?;
    page.conversations
        .into_iter()
        .find(|conversation| conversation.id == id)
        .ok_or_else(|| laravel::abort(404))
}

/// A reported message's text, for staff deciding what to do about it. Only a message in this
/// conversation that someone reported; the read is written to the audit log in the same
/// transaction, before the text leaves the server.
pub async fn read_reported(
    staff: &User,
    conversation: &Conversation,
    message: &Message,
    request: &Request,
) -> laravel::Result<serde_json::Value> {
    let message_id = message.id;
    // Reported, with a report still open: the view counts only those. A disappearing message
    // someone reported waits past its time (the sweep skips it) so staff can read it before
    // deciding; once decided it's private again and the next sweep deletes it.
    let reported = db::query!("SELECT EXISTS (SELECT 1 FROM reported_messages WHERE message_id = {message_id})")
        .scalar::<bool>()
        .await?
        .unwrap_or(false);
    if message.conversation_id != conversation.id || message.kind != "text" || !reported {
        return Err(laravel::abort(404));
    }
    let body = match &message.body {
        Some(body) => body.as_str().to_owned(),
        None => return Err(laravel::abort(404)),
    };

    db::transaction(async |_| {
        audit::record(
            staff,
            "message.read_reported",
            ("message", message_id),
            json!({ "conversation_id": conversation.id, "author_id": message.user_id }),
            Some(request),
        )
        .await
    })
    .await?;

    Ok(json!({ "id": message_id, "body": body }))
}

/// Whether `reporter` may report `message_id` (see `reports::file`), meaning they can read it and
/// it isn't their own: they joined before it was sent, and they've accepted, or it's a one-to-one
/// request they're reading. Someone invited to a group sees only the invitation, and in a group
/// text from someone a block stands between and the reporter is hidden, so neither is reportable.
pub async fn reportable(message_id: i64, reporter: i64) -> laravel::Result<bool> {
    Ok(db::query!(
        "SELECT EXISTS (SELECT 1 FROM messages msg JOIN conversations c ON c.id = msg.conversation_id \
         JOIN conversation_members m ON m.conversation_id = msg.conversation_id AND m.user_id = {reporter} \
         WHERE msg.id = {message_id} AND msg.kind = 'text' AND msg.user_id IS DISTINCT FROM {reporter} \
         AND (m.status = 'active' OR (m.status = 'request' AND c.kind = 'direct')) AND msg.id > m.visible_from \
         AND (msg.expires_at IS NULL OR msg.expires_at > now()) \
         AND NOT EXISTS (SELECT 1 FROM users u WHERE u.id = msg.user_id AND u.banned_at IS NOT NULL) \
         AND (c.kind = 'direct' OR NOT EXISTS (SELECT 1 FROM blocks b \
             WHERE (b.blocker_id = {reporter} AND b.blocked_id = msg.user_id) \
                OR (b.blocker_id = msg.user_id AND b.blocked_id = {reporter}))))"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}

/// Re-encrypts message bodies and group names still under a previous key, so it can be retired.
pub async fn reencrypt() -> laravel::Result<u64> {
    use laravel::model::update;
    use laravel::stream::TryStreamExt;

    let mut done = 0;
    let mut messages = Message::query().filter(!Message::body.is_null()).lazy_by_id(500);
    while let Some(mut message) = messages.try_next().await? {
        if let Some(body) = message.body.clone()
            && body.uses_previous_key()
        {
            update!(message {
                body: Some(body.into_inner())
            })
            .await?;
            done += 1;
        }
    }
    let mut groups = Conversation::query()
        .filter(!Conversation::name.is_null())
        .lazy_by_id(500);
    while let Some(mut conversation) = groups.try_next().await? {
        if let Some(name) = conversation.name.clone()
            && name.uses_previous_key()
        {
            update!(conversation {
                name: Some(name.into_inner())
            })
            .await?;
            done += 1;
        }
    }

    Ok(done)
}
