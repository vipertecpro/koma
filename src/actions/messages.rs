//! Private messages: starting conversations, sending, reading, requests, groups and disappearing
//! messages. Every page and API route goes through here, so the rules live in one place:
//!
//! - Only a conversation's members may read or write it. Everyone else gets "not found", whether
//!   the conversation exists or not.
//! - Writing to someone who doesn't follow you starts a **request**. They see it in their requests
//!   folder and accept or decline; until they accept, you may send three messages, nothing you
//!   send shows as seen, and you aren't told if they decline.
//! - Bodies and group names are encrypted with the app key before they reach the database.
//! - Live signals carry ids only and go to the people who are members when they're sent.
//!
//! See docs/23-messages.md.

use std::collections::HashMap;

use laravel::crypt;
use laravel::db;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, invalid};
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::posts;
use crate::events::signals::{Signal, Typing};
use crate::models::{Conversation, User};

pub const MAX_BODY: usize = 2_000;
pub const MAX_NAME: usize = 60;
/// People a group may hold, counting those who haven't accepted yet.
pub const MAX_MEMBERS: i64 = 32;
/// Messages someone may send before the person they wrote to accepts.
pub const REQUEST_CAP: i64 = 3;
pub const DAY: i32 = 86_400;
pub const WEEK: i32 = 604_800;
const PAGE: i64 = 30;
/// The most newer messages one catch-up returns; past that the client loads the newest page.
const CATCH_UP: i64 = 100;
const LIST_PAGE: i64 = 20;
const UNREACHABLE: &str = "You can't message that person.";

/// A message as the composer sends it.
#[laravel::input]
#[validate(authenticated)]
pub struct MessageForm {
    /// `send` checks the 2,000 after cleaning.
    #[validate(required, max_length(4000))]
    pub body: String,
}

/// A new conversation: a person's handle and a first message, or a group's name and members.
#[laravel::input]
#[validate(authenticated)]
pub struct NewConversation {
    #[validate(max_length(40))]
    pub to: Option<String>,
    #[validate(max_length(4000))]
    pub body: Option<String>,
    #[validate(max_length(200))]
    pub name: Option<String>,
    #[serde(default)]
    pub handles: Vec<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SettingsForm {
    #[validate(max_length(200))]
    pub name: Option<String>,
    /// "off", "day" or "week".
    #[validate(max_length(10))]
    pub disappearing: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MembersForm {
    #[serde(default)]
    pub handles: Vec<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RoleForm {
    #[validate(required, max_length(10))]
    pub role: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ReadForm {
    pub message_id: i64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ReceiptsForm {
    pub on: bool,
}

/// Someone's place in a conversation.
#[derive(Clone, Debug, db::FromRow)]
pub struct Member {
    pub user_id: i64,
    pub role: String,
    pub status: String,
    pub visible_from: i64,
    pub read_message_id: i64,
    pub seen_message_id: i64,
    pub unread_count: i32,
}

impl Member {
    pub fn is_admin(&self) -> bool {
        self.role == "admin" && self.status == "active"
    }

    pub fn is_active(&self) -> bool {
        self.status == "active"
    }

    pub fn is_request(&self) -> bool {
        self.status == "request"
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Person {
    pub id: i64,
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub verified: bool,
}

/// A conversation in someone's inbox or requests.
#[derive(Clone, Debug, Serialize)]
pub struct ConversationCard {
    pub id: i64,
    pub kind: String,
    pub title: String,
    /// The first few other people, for the avatars.
    pub people: Vec<Person>,
    pub members_count: i32,
    pub last: Option<Preview>,
    pub unread: i32,
    pub status: String,
    pub disappear_after: Option<i32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Preview {
    pub id: i64,
    pub by_me: bool,
    pub author: Option<String>,
    /// The start of the text, or a description of an event.
    pub text: String,
    pub at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Unread {
    /// Unread messages in accepted conversations.
    pub inbox: i64,
    /// Requests with something unread.
    pub requests: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConversationList {
    pub folder: &'static str,
    pub conversations: Vec<ConversationCard>,
    pub next: Option<i64>,
    pub unread: Unread,
    pub read_receipts: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct MemberCard {
    pub person: Person,
    pub role: String,
    pub status: String,
    pub is_me: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct MessageCard {
    pub id: i64,
    pub author_id: Option<i64>,
    pub by_me: bool,
    pub kind: String,
    pub text: Option<String>,
    pub event: Option<EventCard>,
    pub at: String,
    pub expires_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EventCard {
    pub kind: String,
    pub description: String,
}

/// How far another member has seen, shown only when both of you have receipts on.
#[derive(Clone, Debug, Serialize)]
pub struct Seen {
    pub user_id: i64,
    pub message_id: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConversationView {
    pub id: i64,
    pub kind: String,
    pub name: Option<String>,
    pub title: String,
    pub role: String,
    pub status: String,
    pub members: Vec<MemberCard>,
    /// Everyone these messages mention, members or not: writers who have since left, and the
    /// people events name.
    pub people: Vec<Person>,
    pub members_count: i32,
    pub disappear_after: Option<i32>,
    /// Why the composer is closed, when it is.
    pub send_block: Option<String>,
    pub read_receipts: bool,
    /// Oldest first.
    pub messages: Vec<MessageCard>,
    /// Where older messages start, when there are any.
    pub next: Option<i64>,
    /// With `after`: more newer messages wait than one answer carries, so load the newest page
    /// instead.
    pub more: bool,
    pub seen: Vec<Seen>,
    pub read_message_id: i64,
}

/// Which messages a view carries.
#[derive(Clone, Copy, Debug)]
pub enum Window {
    /// The newest page, or the page before a message id.
    Before(Option<i64>),
    /// Everything after a message id, oldest first, for catching up after a dropped connection
    /// or a phone waking up.
    After(i64),
}

/// The cheap question a client asks while it has no live connection: has anything in my inbox
/// or requests changed? `version` changes whenever a conversation gets a message, someone joins
/// or leaves, a request arrives or is answered, or the unread numbers move.
#[derive(Clone, Debug, Serialize)]
pub struct Pulse {
    pub version: String,
    pub unread: Unread,
}

/// Turns a typed handle ("@Aki_Fan") into the stored form, or nothing if it can't be one.
pub fn normalise_handle(raw: &str) -> Option<String> {
    let handle = raw.trim().trim_start_matches('@').to_ascii_lowercase();
    let valid = (3..=30).contains(&handle.len())
        && handle
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');

    valid.then_some(handle)
}

/// The people behind `handles` who may be messaged by `asker`: onboarded, not banned and not
/// suspended. Anyone else is simply missing from the answer, so callers give one message for all
/// of them and nobody learns which reason applied.
async fn reachable(handles: &[String], asker: i64) -> laravel::Result<HashMap<String, i64>> {
    let list: Vec<String> = handles.iter().filter_map(|raw| normalise_handle(raw)).collect();
    if list.is_empty() {
        return Ok(HashMap::new());
    }
    let list = list.join(",");

    #[derive(db::FromRow)]
    struct Found {
        id: i64,
        handle: String,
    }

    // track B: block filter goes here (leave out anyone who blocked `asker` or whom `asker` blocked)
    let found = db::query!(
        "SELECT id, handle FROM users WHERE handle = ANY(string_to_array({list}, ',')) AND id <> {asker} \
         AND onboarded_at IS NOT NULL AND banned_at IS NULL \
         AND (suspended_until IS NULL OR suspended_until <= now())"
    )
    .select_as::<Found>()
    .await?;

    Ok(found.into_iter().map(|row| (row.handle, row.id)).collect())
}

/// Whether `follower` follows `followee`. Someone who follows you may message you directly;
/// anyone else starts a request.
async fn follows(follower: i64, followee: i64) -> laravel::Result<bool> {
    crate::actions::follows::is_following(follower, followee).await
}

/// Counts `n` new message requests against `sender`'s limits, or says why it can't.
async fn spend_requests(sender: i64, n: u32, field: &'static str) -> laravel::Result<()> {
    if n == 0 {
        return Ok(());
    }
    let limits = [
        (format!("message-requests:hour:{sender}"), Limit::per_hour(10)),
        (format!("message-requests:day:{sender}"), Limit::per_day(30)),
    ];
    for (key, limit) in &limits {
        let room = match rate_limit::check(key, *limit).await? {
            Ok(quota) => quota.remaining(),
            Err(_) => 0,
        };
        if room < n {
            return Err(InvalidInput::new()
                .with(
                    field,
                    "You've sent a lot of message requests. Try again later, or ask them to follow you first.",
                )
                .into());
        }
    }
    for (key, limit) in &limits {
        for _ in 0..n {
            rate_limit::hit(key, *limit).await?;
        }
    }

    Ok(())
}

pub async fn member(conversation_id: i64, user_id: i64) -> laravel::Result<Option<Member>> {
    Ok(db::query!(
        "SELECT user_id, role, status, visible_from, read_message_id, seen_message_id, unread_count \
         FROM conversation_members WHERE conversation_id = {conversation_id} AND user_id = {user_id}"
    )
    .select_as::<Member>()
    .await?
    .into_iter()
    .next())
}

/// `fan`'s place in a conversation they may read: accepted, or a request they haven't answered.
/// Not found for anyone else, exactly as for a conversation that doesn't exist.
pub async fn open(conversation: &Conversation, fan: &User) -> laravel::Result<Member> {
    match member(conversation.id, fan.id).await? {
        Some(member) if member.is_active() || member.is_request() => Ok(member),
        _ => Err(laravel::abort(404)),
    }
}

async fn lock(conversation_id: i64) -> laravel::Result<()> {
    db::query!("SELECT id FROM conversations WHERE id = {conversation_id} FOR UPDATE")
        .scalar::<i64>()
        .await?;

    Ok(())
}

/// Members who hear about a conversation: accepted, and with `requests`, those yet to answer.
async fn audience(conversation_id: i64, except: i64, requests: bool) -> laravel::Result<Vec<i64>> {
    db::query!(
        "SELECT user_id FROM conversation_members WHERE conversation_id = {conversation_id} \
         AND user_id <> {except} AND (status = 'active' OR ({requests} AND status = 'request')) \
         ORDER BY user_id"
    )
    .select_as::<i64>()
    .await
}

fn clean_body(raw: &str, field: &'static str) -> laravel::Result<String> {
    let body = posts::clean(raw);
    if body.is_empty() {
        return Err(InvalidInput::new().with(field, "Write something first.").into());
    }
    if body.chars().count() > MAX_BODY {
        return Err(InvalidInput::new().with(field, "Keep it to 2,000 characters.").into());
    }

    Ok(body)
}

fn clean_name(raw: &str) -> laravel::Result<String> {
    let name: String = posts::clean(raw).split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        invalid!(name => "Give the group a name.");
    }
    if name.chars().count() > MAX_NAME {
        invalid!(name => "Keep the name to 60 characters.");
    }

    Ok(name)
}

/// Starts a conversation with one person, or continues the one you already have, and sends the
/// first message. Returns the conversation's id.
pub async fn start_direct(sender: &User, to: &str, body: &str) -> laravel::Result<i64> {
    let body = clean_body(body, "body")?;
    let found = reachable(&[to.to_owned()], sender.id).await?;
    let Some(&recipient) = found.values().next() else {
        invalid!(to => UNREACHABLE);
    };

    let key = format!("{}:{}", sender.id.min(recipient), sender.id.max(recipient));
    let existing = db::query!("SELECT id FROM conversations WHERE direct_key = {key}")
        .scalar::<i64>()
        .await?;

    let conversation_id = match existing {
        Some(id) => id,
        None => {
            let accepted = follows(recipient, sender.id).await?;
            if !accepted {
                spend_requests(sender.id, 1, "to").await?;
            }
            let sender_id = sender.id;
            let status = if accepted { "active" } else { "request" };
            let created = db::transaction(async |_| {
                let id = db::query!(
                    "INSERT INTO conversations (kind, direct_key, created_by, members_count, created_at, updated_at) \
                     VALUES ('direct', {key}, {sender_id}, 2, now(), now()) \
                     ON CONFLICT (direct_key) WHERE direct_key IS NOT NULL DO NOTHING RETURNING id"
                )
                .scalar::<i64>()
                .await?;
                let Some(id) = id else {
                    return Ok(None);
                };
                db::query!(
                    "INSERT INTO conversation_members (conversation_id, user_id, role, status, accepted_at) \
                     VALUES ({id}, {sender_id}, 'member', 'active', now()), \
                            ({id}, {recipient}, 'member', {status}, CASE WHEN {status} = 'active' THEN now() END)"
                )
                .insert()
                .await?;

                Ok(Some(id))
            })
            .await?;

            match created {
                Some(id) => id,
                // Both people started the conversation at the same moment; use the one that won.
                None => db::query!("SELECT id FROM conversations WHERE direct_key = {key}")
                    .scalar::<i64>()
                    .await?
                    .ok_or_else(|| laravel::abort(409))?,
            }
        }
    };

    let conversation = Conversation::find(conversation_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    // Writing back to someone who requested you, even after declining, accepts.
    if let Some(member) = member(conversation_id, sender.id).await?
        && (member.is_request() || member.status == "declined")
    {
        accept(&conversation, sender).await?;
    }
    send_clean(&conversation, sender, body).await?;

    Ok(conversation_id)
}

/// Starts a group with `creator` as its admin. People who follow the creator join straight away;
/// anyone else gets a request. Returns the conversation's id.
pub async fn create_group(creator: &User, name: &str, handles: &[String]) -> laravel::Result<i64> {
    let name = clean_name(name)?;
    let people = resolve_new_members(creator, handles, 0).await?;
    let (requests, joining) = split_by_follow(creator.id, &people).await?;
    spend_requests(creator.id, requests.len() as u32, "handles").await?;

    let creator_id = creator.id;
    let encrypted = crypt::encrypt_string(&name)?;
    let count = people.len() as i64 + 1;

    db::transaction(async |_| {
        let id = db::query!(
            "INSERT INTO conversations (kind, name, created_by, members_count, created_at, updated_at) \
             VALUES ('group', {encrypted}, {creator_id}, {count}, now(), now()) RETURNING id"
        )
        .scalar::<i64>()
        .await?
        .ok_or_else(|| laravel::abort(500))?;
        db::query!(
            "INSERT INTO conversation_members (conversation_id, user_id, role, status, accepted_at) \
             VALUES ({id}, {creator_id}, 'admin', 'active', now())"
        )
        .insert()
        .await?;
        let event = post_event(id, creator_id, json!({ "type": "created" })).await?;
        add_rows(id, creator_id, &joining, &requests, event).await?;
        db::query!(
            "UPDATE conversation_members SET read_message_id = {event}, seen_message_id = {event}, activity_id = {event} \
             WHERE conversation_id = {id} AND user_id = {creator_id}"
        )
        .update()
        .await?;
        // track A: notification goes here (added to a group, or a group request)
        Signal::new("conversation.added", all_of(&joining, &requests), json!({ "conversation_id": id }))
            .dispatch()
            .await?;

        Ok(id)
    })
    .await
}

fn all_of(a: &[i64], b: &[i64]) -> Vec<i64> {
    let mut all: Vec<i64> = a.iter().chain(b).copied().collect();
    all.sort_unstable();
    all
}

/// The people behind `handles`, checked against the group's cap. One message for anyone who
/// can't be added, whatever the reason.
async fn resolve_new_members(adder: &User, handles: &[String], current: i64) -> laravel::Result<Vec<i64>> {
    // Checked before any work, so a huge list costs nothing.
    if handles.len() > MAX_MEMBERS as usize {
        invalid!(handles => "A group holds up to 32 people.");
    }
    let mut wanted: Vec<String> = Vec::new();
    for raw in handles {
        let Some(handle) = normalise_handle(raw) else {
            invalid!(handles => "Check the handles: one of them can't be added.");
        };
        if !wanted.contains(&handle) {
            wanted.push(handle);
        }
    }
    if wanted.is_empty() {
        invalid!(handles => "Add at least one person.");
    }
    if current + wanted.len() as i64 > MAX_MEMBERS - i64::from(current == 0) {
        invalid!(handles => "A group holds up to 32 people.");
    }
    let found = reachable(&wanted, adder.id).await?;
    if let Some(missing) = wanted.iter().find(|handle| !found.contains_key(*handle)) {
        return Err(InvalidInput::new()
            .with("handles", format!("@{missing} can't be added."))
            .into());
    }

    let mut ids: Vec<i64> = wanted.iter().map(|handle| found[handle]).collect();
    ids.sort_unstable();
    Ok(ids)
}

/// Splits people into those who'll get a request (they don't follow `adder`) and those who join.
async fn split_by_follow(adder: i64, people: &[i64]) -> laravel::Result<(Vec<i64>, Vec<i64>)> {
    if people.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let list = people.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let followers = db::query!(
        "SELECT follower_id FROM follows WHERE followee_id = {adder} \
         AND follower_id = ANY(string_to_array({list}, ',')::bigint[])"
    )
    .select_as::<i64>()
    .await?;
    let (joining, requests): (Vec<i64>, Vec<i64>) = people.iter().partition(|id| followers.contains(id));

    Ok((requests, joining))
}

/// Puts people into a group, or back into it after they left, declined or were removed. They
/// see what's said from `from` on, and start with one unread so the group stands out.
async fn add_rows(id: i64, adder: i64, joining: &[i64], requests: &[i64], from: i64) -> laravel::Result<()> {
    for (people, status) in [(joining, "active"), (requests, "request")] {
        if people.is_empty() {
            continue;
        }
        let list = people.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        db::query!(
            "INSERT INTO conversation_members (conversation_id, user_id, role, status, invited_by, visible_from, \
                 read_message_id, seen_message_id, unread_count, activity_id, joined_at, accepted_at, left_at) \
             SELECT {id}, person, 'member', {status}, {adder}, {from} - 1, {from} - 1, {from} - 1, 1, {from}, now(), \
                    CASE WHEN {status} = 'active' THEN now() END, NULL \
             FROM unnest(string_to_array({list}, ',')::bigint[]) AS person \
             ON CONFLICT (conversation_id, user_id) DO UPDATE SET role = 'member', status = EXCLUDED.status, \
                 invited_by = EXCLUDED.invited_by, visible_from = EXCLUDED.visible_from, \
                 read_message_id = EXCLUDED.read_message_id, seen_message_id = EXCLUDED.seen_message_id, \
                 unread_count = 1, activity_id = EXCLUDED.activity_id, joined_at = now(), \
                 accepted_at = EXCLUDED.accepted_at, left_at = NULL"
        )
        .insert()
        .await?;
    }

    Ok(())
}

/// Records an event such as "renamed the group" in the conversation, with ids only.
async fn post_event(conversation_id: i64, actor: i64, event: Value) -> laravel::Result<i64> {
    let event = event.to_string();
    let id = db::query!(
        "INSERT INTO messages (conversation_id, user_id, kind, event, created_at) \
         VALUES ({conversation_id}, {actor}, 'event', {event}::jsonb, now()) RETURNING id"
    )
    .scalar::<i64>()
    .await?
    .ok_or_else(|| laravel::abort(500))?;
    db::query!(
        "UPDATE conversations SET messages_count = messages_count + 1, last_message_id = {id}, \
         last_message_at = now(), updated_at = now() WHERE id = {conversation_id}"
    )
    .update()
    .await?;
    db::query!(
        "UPDATE conversation_members SET activity_id = {id} \
         WHERE conversation_id = {conversation_id} AND status IN ('active', 'request')"
    )
    .update()
    .await?;

    Ok(id)
}

/// Sends a message as `sender`, who must be a member. Answering a request accepts it.
pub async fn send(conversation: &Conversation, sender: &User, body: &str) -> laravel::Result<i64> {
    let body = clean_body(body, "body")?;
    let member = open(conversation, sender).await?;
    if member.is_request() {
        accept(conversation, sender).await?;
    }

    send_clean(conversation, sender, body).await
}

async fn send_clean(conversation: &Conversation, sender: &User, body: String) -> laravel::Result<i64> {
    let (id, sender_id) = (conversation.id, sender.id);
    let encrypted = crypt::encrypt_string(&body)?;
    let receipts = read_receipts(sender_id).await?;

    db::transaction(async |_| {
        lock(id).await?;
        let Some(me) = member(id, sender_id).await? else {
            return Err(laravel::abort(404));
        };
        if !me.is_active() {
            return Err(laravel::abort(404));
        }
        if let Some(reason) = send_block(id, conversation.is_group(), sender_id).await? {
            return Err(InvalidInput::new().with("body", reason).into());
        }
        // track B: block filter goes here (a direct conversation with someone who blocked you)

        let message_id = db::query!(
            "INSERT INTO messages (conversation_id, user_id, kind, body, expires_at, created_at) \
             SELECT {id}, {sender_id}, 'text', {encrypted}, now() + make_interval(secs => disappear_after), now() \
             FROM conversations WHERE id = {id} RETURNING id"
        )
        .scalar::<i64>()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
        db::query!(
            "UPDATE conversations SET messages_count = messages_count + 1, last_message_id = {message_id}, \
             last_message_at = now(), updated_at = now() WHERE id = {id}"
        )
        .update()
        .await?;
        db::query!(
            "UPDATE conversation_members SET activity_id = {message_id}, \
                 unread_count = unread_count + CASE WHEN user_id = {sender_id} THEN 0 ELSE 1 END, \
                 read_message_id = CASE WHEN user_id = {sender_id} THEN {message_id} ELSE read_message_id END, \
                 seen_message_id = CASE WHEN user_id = {sender_id} AND {receipts} THEN {message_id} \
                                   ELSE seen_message_id END \
             WHERE conversation_id = {id} AND status IN ('active', 'request')"
        )
        .update()
        .await?;

        let recipients = audience(id, sender_id, true).await?;
        // track A: notification goes here (a new message, or a new request)
        Signal::new(
            "message.sent",
            recipients,
            json!({ "conversation_id": id, "message_id": message_id }),
        )
        .dispatch()
        .await?;

        Ok(message_id)
    })
    .await
}

/// Why `sender` can't write here right now: a direct conversation whose other person hasn't
/// accepted, once three messages are waiting. Declining reads exactly like not answering yet.
async fn send_block(conversation_id: i64, group: bool, sender: i64) -> laravel::Result<Option<&'static str>> {
    if group {
        return Ok(None);
    }
    let waiting = db::query!(
        "SELECT EXISTS (SELECT 1 FROM conversation_members WHERE conversation_id = {conversation_id} \
             AND user_id <> {sender} AND status <> 'active')"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false);
    if !waiting {
        return Ok(None);
    }
    let sent = db::query!(
        "SELECT count(*) FROM messages WHERE conversation_id = {conversation_id} AND user_id = {sender} \
         AND kind = 'text'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    Ok((sent >= REQUEST_CAP).then_some("They haven't accepted your request yet. You can write more once they do."))
}

async fn read_receipts(user_id: i64) -> laravel::Result<bool> {
    Ok(db::query!("SELECT read_receipts FROM users WHERE id = {user_id}")
        .scalar::<bool>()
        .await?
        .unwrap_or(false))
}

pub async fn set_read_receipts(fan: &User, on: bool) -> laravel::Result<()> {
    let id = fan.id;
    db::query!("UPDATE users SET read_receipts = {on} WHERE id = {id}")
        .update()
        .await?;

    Ok(())
}

/// Moves `reader`'s read position up to `message_id` and recounts what's left unread. Others see
/// it as "Seen" only when the reader has accepted and has receipts on, and only those who keep
/// their own receipts on are told.
pub async fn read(conversation: &Conversation, reader: &User, message_id: i64) -> laravel::Result<i32> {
    let me = open(conversation, reader).await?;
    let (id, reader_id) = (conversation.id, reader.id);
    let upto = message_id.min(conversation.last_message_id.unwrap_or(0));
    if upto <= me.read_message_id {
        return Ok(me.unread_count);
    }
    let receipts = me.is_active() && read_receipts(reader_id).await?;
    let from = me.visible_from;

    db::transaction(async |_| {
        let unread = db::query!(
            "SELECT count(*)::int FROM messages WHERE conversation_id = {id} AND id > {upto} AND id > {from} \
             AND kind = 'text' AND user_id IS DISTINCT FROM {reader_id} \
             AND (expires_at IS NULL OR expires_at > now())"
        )
        .scalar::<i32>()
        .await?
        .unwrap_or(0);
        db::query!(
            "UPDATE conversation_members SET read_message_id = greatest(read_message_id, {upto}), \
                 unread_count = {unread}, \
                 seen_message_id = CASE WHEN {receipts} THEN greatest(seen_message_id, {upto}) ELSE seen_message_id END \
             WHERE conversation_id = {id} AND user_id = {reader_id}"
        )
        .update()
        .await?;
        if receipts && upto > me.seen_message_id {
            let watchers = db::query!(
                "SELECT m.user_id FROM conversation_members m JOIN users u ON u.id = m.user_id \
                 WHERE m.conversation_id = {id} AND m.user_id <> {reader_id} AND m.status = 'active' \
                 AND u.read_receipts ORDER BY m.user_id"
            )
            .select_as::<i64>()
            .await?;
            Signal::new(
                "conversation.seen",
                watchers,
                json!({ "conversation_id": id, "user_id": reader_id, "message_id": upto }),
            )
            .dispatch()
            .await?;
        }
        // The reader's other tabs and devices update their unread badge.
        let totals = self::unread(reader_id).await?;
        Signal::new(
            "conversation.read",
            vec![reader_id],
            json!({ "conversation_id": id, "unread": totals }),
        )
        .dispatch()
        .await?;

        Ok(unread)
    })
    .await
}

/// Tells the other accepted members that `fan` is typing. Best-effort: it's stale in seconds.
pub async fn typing(conversation: &Conversation, fan: &User) -> laravel::Result<()> {
    let me = open(conversation, fan).await?;
    if !me.is_active() {
        return Err(laravel::abort(404));
    }
    let recipients = audience(conversation.id, fan.id, false).await?;
    if let Err(error) = Typing::new(recipients, conversation.id, fan.id).dispatch().await {
        tracing::warn!("Typing signal not sent: {error}");
    }

    Ok(())
}

/// Accepts a request: the conversation moves to the inbox, and the others learn it was accepted.
pub async fn accept(conversation: &Conversation, fan: &User) -> laravel::Result<()> {
    let (id, fan_id, group) = (conversation.id, fan.id, conversation.is_group());

    db::transaction(async |_| {
        lock(id).await?;
        let changed = db::query!(
            "UPDATE conversation_members SET status = 'active', accepted_at = now() \
             WHERE conversation_id = {id} AND user_id = {fan_id} AND status IN ('request', 'declined')"
        )
        .update()
        .await?;
        if changed == 0 {
            return Ok(());
        }
        recount_members(id).await?;
        if group {
            post_event(id, fan_id, json!({ "type": "joined" })).await?;
        }
        let others = audience(id, fan_id, false).await?;
        Signal::new("conversation.updated", others, json!({ "conversation_id": id }))
            .dispatch()
            .await?;

        Ok(())
    })
    .await
}

/// Declines a request. It leaves the requests folder; whoever sent it isn't told.
pub async fn decline(conversation: &Conversation, fan: &User) -> laravel::Result<()> {
    let me = open(conversation, fan).await?;
    if !me.is_request() {
        return Err(laravel::abort(404));
    }
    let (id, fan_id) = (conversation.id, fan.id);

    db::transaction(async |_| {
        lock(id).await?;
        db::query!(
            "UPDATE conversation_members SET status = 'declined', unread_count = 0, left_at = now() \
             WHERE conversation_id = {id} AND user_id = {fan_id} AND status = 'request'"
        )
        .update()
        .await?;
        recount_members(id).await?;

        Ok(())
    })
    .await
}

async fn recount_members(id: i64) -> laravel::Result<()> {
    db::query!(
        "UPDATE conversations SET members_count = (SELECT count(*) FROM conversation_members \
             WHERE conversation_id = {id} AND status IN ('active', 'request')), updated_at = now() \
         WHERE id = {id}"
    )
    .update()
    .await?;

    Ok(())
}

/// Leaves a group. If the last admin leaves, the longest-standing member becomes one, so a group
/// is never left without someone to look after it.
pub async fn leave(conversation: &Conversation, fan: &User) -> laravel::Result<()> {
    if !conversation.is_group() {
        return Err(laravel::abort(404));
    }
    open(conversation, fan).await?;
    let (id, fan_id) = (conversation.id, fan.id);

    db::transaction(async |_| {
        lock(id).await?;
        let changed = db::query!(
            "UPDATE conversation_members SET status = 'left', role = 'member', unread_count = 0, left_at = now() \
             WHERE conversation_id = {id} AND user_id = {fan_id} AND status IN ('active', 'request')"
        )
        .update()
        .await?;
        if changed == 0 {
            return Ok(());
        }
        db::query!(
            "UPDATE conversation_members SET role = 'admin' \
             WHERE conversation_id = {id} AND user_id = ( \
                 SELECT user_id FROM conversation_members WHERE conversation_id = {id} AND status = 'active' \
                 ORDER BY joined_at, user_id LIMIT 1) \
             AND NOT EXISTS (SELECT 1 FROM conversation_members WHERE conversation_id = {id} \
                 AND status = 'active' AND role = 'admin')"
        )
        .update()
        .await?;
        recount_members(id).await?;
        post_event(id, fan_id, json!({ "type": "left" })).await?;
        let others = audience(id, fan_id, false).await?;
        Signal::new("conversation.updated", others, json!({ "conversation_id": id }))
            .dispatch()
            .await?;

        Ok(())
    })
    .await
}

/// An admin's place in a group, or why they can't act: not found for anyone who isn't in it,
/// forbidden for members who aren't admins.
async fn admin(conversation: &Conversation, fan: &User) -> laravel::Result<Member> {
    if !conversation.is_group() {
        return Err(laravel::abort(404));
    }
    let me = open(conversation, fan).await?;
    if !me.is_admin() {
        return Err(laravel::abort(403));
    }

    Ok(me)
}

/// An admin adds people to a group, under the same rules as starting one.
pub async fn add_members(conversation: &Conversation, adder: &User, handles: &[String]) -> laravel::Result<()> {
    admin(conversation, adder).await?;
    let id = conversation.id;
    let current = db::query!(
        "SELECT count(*) FROM conversation_members WHERE conversation_id = {id} AND status IN ('active', 'request')"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    let people = resolve_new_members(adder, handles, current).await?;
    let list = people.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let already = db::query!(
        "SELECT user_id FROM conversation_members WHERE conversation_id = {id} \
         AND user_id = ANY(string_to_array({list}, ',')::bigint[]) AND status IN ('active', 'request')"
    )
    .select_as::<i64>()
    .await?;
    let people: Vec<i64> = people.into_iter().filter(|id| !already.contains(id)).collect();
    if people.is_empty() {
        invalid!(handles => "They're already in the group.");
    }
    let (requests, joining) = split_by_follow(adder.id, &people).await?;
    spend_requests(adder.id, requests.len() as u32, "handles").await?;
    let adder_id = adder.id;

    db::transaction(async |_| {
        lock(id).await?;
        let total = db::query!(
            "SELECT count(*) FROM conversation_members WHERE conversation_id = {id} AND status IN ('active', 'request')"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        if total + people.len() as i64 > MAX_MEMBERS {
            invalid!(handles => "A group holds up to 32 people.");
        }
        let mut last = 0;
        for person in &people {
            last = post_event(id, adder_id, json!({ "type": "added", "target": person })).await?;
        }
        add_rows(id, adder_id, &joining, &requests, last).await?;
        recount_members(id).await?;
        // track A: notification goes here (added to a group, or a group request)
        Signal::new(
            "conversation.added",
            all_of(&joining, &requests),
            json!({ "conversation_id": id }),
        )
        .dispatch()
        .await?;
        let others = audience(id, adder_id, false).await?;
        Signal::new("conversation.updated", others, json!({ "conversation_id": id }))
            .dispatch()
            .await?;

        Ok(())
    })
    .await
}

/// An admin removes someone from a group. Their open page closes at once.
pub async fn remove_member(conversation: &Conversation, admin_user: &User, target: &User) -> laravel::Result<()> {
    admin(conversation, admin_user).await?;
    if target.id == admin_user.id {
        return leave(conversation, admin_user).await;
    }
    let (id, admin_id, target_id) = (conversation.id, admin_user.id, target.id);

    db::transaction(async |_| {
        lock(id).await?;
        let changed = db::query!(
            "UPDATE conversation_members SET status = 'removed', role = 'member', unread_count = 0, left_at = now() \
             WHERE conversation_id = {id} AND user_id = {target_id} AND status IN ('active', 'request')"
        )
        .update()
        .await?;
        if changed == 0 {
            return Err(laravel::abort(404));
        }
        recount_members(id).await?;
        post_event(id, admin_id, json!({ "type": "removed", "target": target_id })).await?;
        Signal::new(
            "conversation.removed",
            vec![target_id],
            json!({ "conversation_id": id }),
        )
        .dispatch()
        .await?;
        let others = audience(id, admin_id, false).await?;
        Signal::new("conversation.updated", others, json!({ "conversation_id": id }))
            .dispatch()
            .await?;

        Ok(())
    })
    .await
}

/// An admin makes someone an admin, or a member again. A group always keeps one admin.
pub async fn set_role(
    conversation: &Conversation,
    admin_user: &User,
    target: &User,
    role: &str,
) -> laravel::Result<()> {
    admin(conversation, admin_user).await?;
    if role != "admin" && role != "member" {
        invalid!(role => "Choose admin or member.");
    }
    let (id, admin_id, target_id) = (conversation.id, admin_user.id, target.id);
    let role = role.to_owned();

    db::transaction(async |_| {
        lock(id).await?;
        let Some(person) = member(id, target_id).await? else {
            return Err(laravel::abort(404));
        };
        if !person.is_active() {
            return Err(laravel::abort(404));
        }
        if person.role == role {
            return Ok(());
        }
        if role == "member" {
            let admins = db::query!(
                "SELECT count(*) FROM conversation_members WHERE conversation_id = {id} \
                 AND status = 'active' AND role = 'admin'"
            )
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
            if admins <= 1 {
                invalid!(role => "Make someone else an admin first.");
            }
        }
        db::query!(
            "UPDATE conversation_members SET role = {role} WHERE conversation_id = {id} AND user_id = {target_id}"
        )
        .update()
        .await?;
        let kind = if role == "admin" { "promoted" } else { "demoted" };
        post_event(id, admin_id, json!({ "type": kind, "target": target_id })).await?;
        let others = audience(id, admin_id, false).await?;
        Signal::new("conversation.updated", others, json!({ "conversation_id": id }))
            .dispatch()
            .await?;

        Ok(())
    })
    .await
}

fn timer(choice: &str) -> laravel::Result<Option<i32>> {
    Ok(match choice {
        "off" => None,
        "day" => Some(DAY),
        "week" => Some(WEEK),
        _ => invalid!(disappearing => "Choose off, 24 hours or 7 days."),
    })
}

/// Renames a group (admins) or sets how long new messages last (admins of a group, either person
/// in a direct conversation). Messages already sent keep the timer they were sent with.
pub async fn update_settings(conversation: &Conversation, fan: &User, form: &SettingsForm) -> laravel::Result<()> {
    let me = open(conversation, fan).await?;
    if !me.is_active() {
        return Err(laravel::abort(404));
    }
    let name = match &form.name {
        Some(name) => {
            if !conversation.is_group() {
                return Err(laravel::abort(404));
            }
            Some(clean_name(name)?)
        }
        None => None,
    };
    let disappear = match &form.disappearing {
        Some(choice) => Some(timer(choice)?),
        None => None,
    };
    if conversation.is_group() && !me.is_admin() {
        return Err(laravel::abort(403));
    }
    let (id, fan_id) = (conversation.id, fan.id);
    let current = conversation.disappear_after;
    let old_name = conversation.name.as_ref().map(|name| name.as_str().to_owned());

    db::transaction(async |_| {
        lock(id).await?;
        let mut changed = false;
        if let Some(name) = &name
            && old_name.as_deref() != Some(name.as_str())
        {
            let encrypted = crypt::encrypt_string(name)?;
            db::query!("UPDATE conversations SET name = {encrypted}, updated_at = now() WHERE id = {id}")
                .update()
                .await?;
            post_event(id, fan_id, json!({ "type": "renamed" })).await?;
            changed = true;
        }
        if let Some(seconds) = disappear
            && seconds != current
        {
            db::query!("UPDATE conversations SET disappear_after = {seconds}, updated_at = now() WHERE id = {id}")
                .update()
                .await?;
            post_event(id, fan_id, json!({ "type": "timer", "seconds": seconds })).await?;
            changed = true;
        }
        if changed {
            let others = audience(id, fan_id, true).await?;
            Signal::new("conversation.updated", others, json!({ "conversation_id": id }))
                .dispatch()
                .await?;
        }

        Ok(())
    })
    .await
}

/// What `fan` has unread, for the badge on every page.
pub async fn unread(fan_id: i64) -> laravel::Result<Unread> {
    #[derive(db::FromRow)]
    struct Row {
        inbox: i64,
        requests: i64,
    }

    let row = db::query!(
        "SELECT coalesce(sum(unread_count) FILTER (WHERE status = 'active'), 0)::bigint AS inbox, \
                count(*) FILTER (WHERE status = 'request') AS requests \
         FROM conversation_members WHERE user_id = {fan_id} AND unread_count > 0 AND status IN ('active', 'request')"
    )
    .select_as::<Row>()
    .await?
    .into_iter()
    .next();

    Ok(row.map_or(Unread { inbox: 0, requests: 0 }, |row| Unread {
        inbox: row.inbox,
        requests: row.requests,
    }))
}

fn decrypt(cipher: Option<String>) -> Option<String> {
    // A value no key can open (one written under a key since retired) reads as unavailable
    // rather than failing the whole page.
    cipher.map(|cipher| crypt::decrypt_string(&cipher).unwrap_or_else(|_| "This message can't be shown.".into()))
}

fn iso(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn avatar(path: Option<String>) -> Option<String> {
    path.map(|path| format!("/storage/{path}"))
}

#[derive(db::FromRow)]
struct PersonRow {
    id: i64,
    name: String,
    handle: String,
    avatar_path: Option<String>,
    verified: bool,
}

impl From<PersonRow> for Person {
    fn from(row: PersonRow) -> Self {
        Person {
            id: row.id,
            name: row.name,
            handle: row.handle,
            avatar_url: avatar(row.avatar_path),
            verified: row.verified,
        }
    }
}

async fn people(ids: &[i64]) -> laravel::Result<HashMap<i64, Person>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let rows = db::query!(
        "SELECT id, name, handle, avatar_path, verified_at IS NOT NULL AS verified FROM users \
         WHERE id = ANY(string_to_array({list}, ',')::bigint[])"
    )
    .select_as::<PersonRow>()
    .await?;

    Ok(rows.into_iter().map(|row| (row.id, Person::from(row))).collect())
}

fn describe(event: &Value, actor: &str, names: &HashMap<i64, Person>) -> EventCard {
    let kind = event["type"].as_str().unwrap_or("").to_owned();
    let target = event["target"]
        .as_i64()
        .and_then(|id| names.get(&id))
        .map_or_else(|| "someone".to_owned(), |person| person.name.clone());
    let description = match kind.as_str() {
        "created" => format!("{actor} started the group"),
        "joined" => format!("{actor} joined"),
        "left" => format!("{actor} left"),
        "added" => format!("{actor} added {target}"),
        "removed" => format!("{actor} removed {target}"),
        "promoted" => format!("{actor} made {target} an admin"),
        "demoted" => format!("{actor} made {target} a member"),
        "renamed" => format!("{actor} renamed the group"),
        "timer" => match event["seconds"].as_i64() {
            Some(86_400) => format!("{actor} set messages to disappear after 24 hours"),
            Some(604_800) => format!("{actor} set messages to disappear after 7 days"),
            _ => format!("{actor} turned off disappearing messages"),
        },
        _ => format!("{actor} changed something"),
    };

    EventCard { kind, description }
}

fn event_targets(events: &[Option<String>]) -> Vec<i64> {
    events
        .iter()
        .flatten()
        .filter_map(|raw| serde_json::from_str::<Value>(raw).ok())
        .filter_map(|event| event["target"].as_i64())
        .collect()
}

/// One page of `fan`'s inbox or requests, most recent first.
pub async fn list(fan: &User, requests: bool, before: Option<i64>) -> laravel::Result<ConversationList> {
    let fan_id = fan.id;
    let status = if requests { "request" } else { "active" };
    let before = before.unwrap_or(i64::MAX);

    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        kind: String,
        name: Option<String>,
        members_count: i32,
        disappear_after: Option<i32>,
        unread_count: i32,
        activity_id: i64,
        last_id: Option<i64>,
        last_author: Option<i64>,
        last_kind: Option<String>,
        last_body: Option<String>,
        last_event: Option<String>,
        last_at: Option<Timestamp>,
    }

    // The newest message each person may see: after they joined, and not yet disappeared.
    let mut rows = db::query!(
        "SELECT c.id, c.kind, c.name, c.members_count, c.disappear_after, m.unread_count, m.activity_id, \
                l.id AS last_id, l.user_id AS last_author, l.kind AS last_kind, l.body AS last_body, \
                l.event::text AS last_event, l.created_at AS last_at \
         FROM conversation_members m JOIN conversations c ON c.id = m.conversation_id \
         LEFT JOIN LATERAL (SELECT id, user_id, kind, body, event, created_at FROM messages \
             WHERE conversation_id = c.id AND id > m.visible_from \
             AND (expires_at IS NULL OR expires_at > now()) ORDER BY id DESC LIMIT 1) l ON true \
         WHERE m.user_id = {fan_id} AND m.status = {status} AND m.activity_id < {before} \
         ORDER BY m.activity_id DESC, m.conversation_id DESC LIMIT {LIST_PAGE} + 1"
    )
    .select_as::<Row>()
    .await?;

    let next = (rows.len() as i64 > LIST_PAGE).then(|| {
        rows.truncate(LIST_PAGE as usize);
        rows.last().map_or(0, |row| row.activity_id)
    });

    // The other people in each conversation, accepted first, for titles and avatars.
    let ids = rows.iter().map(|row| row.id.to_string()).collect::<Vec<_>>().join(",");
    #[derive(db::FromRow)]
    struct Other {
        conversation_id: i64,
        user_id: i64,
    }
    let others = if rows.is_empty() {
        Vec::new()
    } else {
        db::query!(
            "SELECT conversation_id, user_id FROM ( \
                 SELECT conversation_id, user_id, row_number() OVER ( \
                     PARTITION BY conversation_id ORDER BY (status = 'active') DESC, joined_at, user_id) AS n \
                 FROM conversation_members WHERE conversation_id = ANY(string_to_array({ids}, ',')::bigint[]) \
                 AND user_id <> {fan_id} AND status IN ('active', 'request') \
             ) ranked WHERE n <= 3 ORDER BY conversation_id, n"
        )
        .select_as::<Other>()
        .await?
    };
    let mut wanted: Vec<i64> = others.iter().map(|row| row.user_id).collect();
    wanted.extend(rows.iter().filter_map(|row| row.last_author));
    wanted.extend(event_targets(
        &rows.iter().map(|row| row.last_event.clone()).collect::<Vec<_>>(),
    ));
    wanted.sort_unstable();
    wanted.dedup();
    let names = people(&wanted).await?;

    let conversations = rows
        .into_iter()
        .map(|row| {
            let people: Vec<Person> = others
                .iter()
                .filter(|other| other.conversation_id == row.id)
                .filter_map(|other| names.get(&other.user_id).cloned())
                .collect();
            let title = match (row.kind.as_str(), decrypt(row.name)) {
                ("group", Some(name)) => name,
                _ => people
                    .first()
                    .map_or_else(|| "Just you".to_owned(), |person| person.name.clone()),
            };
            let last = row.last_id.map(|last_id| {
                let by_me = row.last_author == Some(fan_id);
                let author = row
                    .last_author
                    .and_then(|id| names.get(&id))
                    .map(|person| if by_me { "You".to_owned() } else { person.name.clone() });
                let text = match row.last_kind.as_deref() {
                    Some("text") => decrypt(row.last_body.clone())
                        .map(|text| snippet(&text))
                        .unwrap_or_default(),
                    _ => {
                        let event = row
                            .last_event
                            .as_deref()
                            .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                            .unwrap_or(Value::Null);
                        describe(&event, author.as_deref().unwrap_or("Someone"), &names).description
                    }
                };
                Preview {
                    id: last_id,
                    by_me,
                    author,
                    text,
                    at: row.last_at.map(iso).unwrap_or_default(),
                }
            });

            ConversationCard {
                id: row.id,
                kind: row.kind,
                title,
                people,
                members_count: row.members_count,
                last,
                unread: row.unread_count,
                status: status.to_owned(),
                disappear_after: row.disappear_after,
            }
        })
        .collect();

    Ok(ConversationList {
        folder: if requests { "requests" } else { "inbox" },
        conversations,
        next,
        unread: unread(fan_id).await?,
        read_receipts: read_receipts(fan_id).await?,
    })
}

fn snippet(text: &str) -> String {
    let line = text.lines().next().unwrap_or("");
    let mut short: String = line.chars().take(80).collect();
    if line.chars().count() > 80 || text.lines().count() > 1 {
        short.push('…');
    }
    short
}

/// A conversation as its member sees it, with one page of messages: the newest, or those before
/// `before`.
pub async fn view(conversation: &Conversation, fan: &User, before: Option<i64>) -> laravel::Result<ConversationView> {
    view_window(conversation, fan, Window::Before(before)).await
}

/// A conversation as its member sees it, with the messages `window` asks for.
pub async fn view_window(conversation: &Conversation, fan: &User, window: Window) -> laravel::Result<ConversationView> {
    let me = open(conversation, fan).await?;
    let (id, fan_id) = (conversation.id, fan.id);
    let from = me.visible_from;

    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        user_id: Option<i64>,
        kind: String,
        body: Option<String>,
        event: Option<String>,
        expires_at: Option<Timestamp>,
        created_at: Timestamp,
    }

    // Messages are numbered in the order they commit within a conversation (every insert holds the
    // conversation's row lock), so "after the last one I have" never skips one.
    let (rows, next, more) = match window {
        Window::Before(before) => {
            let before = before.unwrap_or(i64::MAX);
            let mut rows = db::query!(
                "SELECT msg.id, msg.user_id, msg.kind, msg.body, msg.event::text AS event, msg.expires_at, msg.created_at \
                 FROM messages msg LEFT JOIN users u ON u.id = msg.user_id \
                 WHERE msg.conversation_id = {id} AND msg.id > {from} AND msg.id < {before} \
                 AND (msg.expires_at IS NULL OR msg.expires_at > now()) \
                 AND (u.id IS NULL OR u.banned_at IS NULL OR msg.kind = 'event') \
                 ORDER BY msg.id DESC LIMIT {PAGE} + 1"
            )
            .select_as::<Row>()
            .await?;
            let next = (rows.len() as i64 > PAGE).then(|| {
                rows.truncate(PAGE as usize);
                rows.last().map_or(0, |row| row.id)
            });
            rows.reverse();
            (rows, next, false)
        }
        Window::After(after) => {
            let after = after.max(from);
            let mut rows = db::query!(
                "SELECT msg.id, msg.user_id, msg.kind, msg.body, msg.event::text AS event, msg.expires_at, msg.created_at \
                 FROM messages msg LEFT JOIN users u ON u.id = msg.user_id \
                 WHERE msg.conversation_id = {id} AND msg.id > {after} \
                 AND (msg.expires_at IS NULL OR msg.expires_at > now()) \
                 AND (u.id IS NULL OR u.banned_at IS NULL OR msg.kind = 'event') \
                 ORDER BY msg.id LIMIT {CATCH_UP} + 1"
            )
            .select_as::<Row>()
            .await?;
            let more = rows.len() as i64 > CATCH_UP;
            rows.truncate(CATCH_UP as usize);
            (rows, None, more)
        }
    };

    #[derive(db::FromRow)]
    struct MemberRow {
        user_id: i64,
        role: String,
        status: String,
        seen_message_id: i64,
        read_receipts: bool,
    }
    let member_rows = db::query!(
        "SELECT m.user_id, m.role, m.status, m.seen_message_id, u.read_receipts \
         FROM conversation_members m JOIN users u ON u.id = m.user_id \
         WHERE m.conversation_id = {id} AND m.status IN ('active', 'request') \
         ORDER BY (m.role = 'admin') DESC, (m.status = 'active') DESC, m.joined_at, m.user_id"
    )
    .select_as::<MemberRow>()
    .await?;

    let mut wanted: Vec<i64> = member_rows.iter().map(|row| row.user_id).collect();
    wanted.extend(rows.iter().filter_map(|row| row.user_id));
    wanted.extend(event_targets(
        &rows.iter().map(|row| row.event.clone()).collect::<Vec<_>>(),
    ));
    wanted.sort_unstable();
    wanted.dedup();
    let names = people(&wanted).await?;

    let my_receipts = read_receipts(fan_id).await?;
    // Receipts are mutual: you see others' only while yours are on, and only theirs that are on.
    let seen = match my_receipts && me.is_active() {
        true => member_rows
            .iter()
            .filter(|row| row.user_id != fan_id && row.status == "active" && row.read_receipts)
            .filter(|row| row.seen_message_id > 0)
            .map(|row| Seen {
                user_id: row.user_id,
                message_id: row.seen_message_id,
            })
            .collect(),
        false => Vec::new(),
    };

    let members: Vec<MemberCard> = member_rows
        .iter()
        .filter_map(|row| {
            names.get(&row.user_id).map(|person| MemberCard {
                person: person.clone(),
                role: row.role.clone(),
                status: row.status.clone(),
                is_me: row.user_id == fan_id,
            })
        })
        .collect();

    let messages = rows
        .into_iter()
        .map(|row| {
            let author = row.user_id.and_then(|id| names.get(&id));
            let event = row
                .event
                .as_deref()
                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                .map(|event| {
                    let actor = match row.user_id == Some(fan_id) {
                        true => "You".to_owned(),
                        false => author.map_or_else(|| "Someone".to_owned(), |person| person.name.clone()),
                    };
                    describe(&event, &actor, &names)
                });
            MessageCard {
                id: row.id,
                author_id: row.user_id,
                by_me: row.user_id == Some(fan_id),
                kind: row.kind,
                text: decrypt(row.body),
                event,
                at: iso(row.created_at),
                expires_at: row.expires_at.map(iso),
            }
        })
        .collect();

    let name = conversation.name.as_ref().map(|name| name.as_str().to_owned());
    let title = match (&name, conversation.is_group()) {
        (Some(name), true) => name.clone(),
        _ => members
            .iter()
            .find(|member| !member.is_me)
            .map_or_else(|| "Just you".to_owned(), |member| member.person.name.clone()),
    };
    let send_block = match me.is_request() {
        true => None,
        false => send_block(id, conversation.is_group(), fan_id)
            .await?
            .map(str::to_owned),
    };

    Ok(ConversationView {
        id,
        kind: conversation.kind.clone(),
        name,
        title,
        role: me.role.clone(),
        status: me.status.clone(),
        members,
        people: {
            let mut people: Vec<Person> = names.into_values().collect();
            people.sort_by_key(|person| person.id);
            people
        },
        members_count: conversation.members_count,
        disappear_after: conversation.disappear_after,
        send_block,
        read_receipts: my_receipts,
        messages,
        next,
        more,
        seen,
        read_message_id: me.read_message_id,
    })
}

/// See `Pulse`. One read of the fan's own membership rows, through the inbox index.
pub async fn pulse(fan_id: i64) -> laravel::Result<Pulse> {
    #[derive(db::FromRow)]
    struct Row {
        activity: i64,
        conversations: i64,
        requests: i64,
        inbox: i64,
        waiting: i64,
    }

    let row = db::query!(
        "SELECT coalesce(sum(activity_id), 0)::bigint AS activity, count(*) AS conversations, \
                count(*) FILTER (WHERE status = 'request') AS requests, \
                coalesce(sum(unread_count) FILTER (WHERE status = 'active'), 0)::bigint AS inbox, \
                count(*) FILTER (WHERE status = 'request' AND unread_count > 0) AS waiting \
         FROM conversation_members WHERE user_id = {fan_id} AND status IN ('active', 'request')"
    )
    .select_as::<Row>()
    .await?
    .into_iter()
    .next();
    let row = row.unwrap_or(Row {
        activity: 0,
        conversations: 0,
        requests: 0,
        inbox: 0,
        waiting: 0,
    });

    Ok(Pulse {
        version: format!(
            "{}.{}.{}.{}.{}",
            row.activity, row.conversations, row.requests, row.inbox, row.waiting
        ),
        unread: Unread {
            inbox: row.inbox,
            requests: row.waiting,
        },
    })
}

/// Deletes messages whose time is up, a batch at a time, and puts each touched conversation's
/// counts and unread numbers right. Returns how many were deleted.
pub async fn sweep() -> laravel::Result<u64> {
    let mut total = 0;
    loop {
        let touched = db::transaction(async |_| {
            let touched = db::query!(
                "WITH gone AS (DELETE FROM messages WHERE id IN ( \
                     SELECT id FROM messages WHERE expires_at <= now() ORDER BY expires_at LIMIT 1000 \
                     FOR UPDATE SKIP LOCKED) RETURNING conversation_id) \
                 SELECT conversation_id FROM gone"
            )
            .select_as::<i64>()
            .await?;
            if touched.is_empty() {
                return Ok(touched);
            }
            let mut ids = touched.clone();
            ids.sort_unstable();
            ids.dedup();
            let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            db::query!(
                "UPDATE conversations c SET messages_count = s.count, last_message_id = s.last_id, \
                     last_message_at = s.last_at \
                 FROM (SELECT c2.id, count(msg.id)::int AS count, max(msg.id) AS last_id, max(msg.created_at) AS last_at \
                       FROM conversations c2 LEFT JOIN messages msg ON msg.conversation_id = c2.id \
                       WHERE c2.id = ANY(string_to_array({list}, ',')::bigint[]) GROUP BY c2.id) s \
                 WHERE c.id = s.id"
            )
            .update()
            .await?;
            db::query!(
                "UPDATE conversation_members m SET unread_count = ( \
                     SELECT count(*) FROM messages msg WHERE msg.conversation_id = m.conversation_id \
                     AND msg.id > m.read_message_id AND msg.id > m.visible_from AND msg.kind = 'text' \
                     AND msg.user_id IS DISTINCT FROM m.user_id) \
                 WHERE m.conversation_id = ANY(string_to_array({list}, ',')::bigint[]) AND m.unread_count > 0"
            )
            .update()
            .await?;

            Ok(touched)
        })
        .await?;
        if touched.is_empty() {
            break;
        }
        total += touched.len() as u64;
    }

    Ok(total)
}

/// People `fan` follows who may be messaged, most recently followed first, for the composer.
pub async fn contacts(fan_id: i64) -> laravel::Result<Vec<Person>> {
    // track B: block filter goes here
    let rows = db::query!(
        "SELECT u.id, u.name, u.handle, u.avatar_path, u.verified_at IS NOT NULL AS verified \
         FROM follows f JOIN users u ON u.id = f.followee_id \
         WHERE f.follower_id = {fan_id} AND u.onboarded_at IS NOT NULL AND u.banned_at IS NULL \
         AND (u.suspended_until IS NULL OR u.suspended_until <= now()) \
         ORDER BY f.created_at DESC, u.id LIMIT 60"
    )
    .select_as::<PersonRow>()
    .await?;

    Ok(rows.into_iter().map(Person::from).collect())
}

/// The person behind a handle, if `fan` may message them, for the composer's "To".
pub async fn recipient(fan_id: i64, handle: &str) -> laravel::Result<Option<Person>> {
    let found = reachable(&[handle.to_owned()], fan_id).await?;
    let ids: Vec<i64> = found.values().copied().collect();

    Ok(people(&ids).await?.into_values().next())
}

pub fn limits() -> Value {
    json!({ "body": MAX_BODY, "name": MAX_NAME, "members": MAX_MEMBERS, "request_cap": REQUEST_CAP })
}
