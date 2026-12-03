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
//! - A block (track B) works here too: neither fan finds the other to message, a direct
//!   conversation between them refuses new messages, a request across it is hidden and can't be
//!   accepted, and in a group neither gets the other's typing, receipts or message signals.
//! - **In a group, a block hides each one's messages from the other, both ways.** Neither sees,
//!   counts, is signalled about or is notified of the other's text, so the page, the inbox
//!   preview, the unread count and the live signals always agree. Hiding is the safer of the two
//!   consistent rules: the blocker never reads the person they blocked. Events ("Ren renamed the
//!   group") still show to everyone, because they describe the group both are still in, and
//!   `conversation.updated` reaches every member so titles and member lists stay right. Blocking
//!   or unblocking recounts the pair's shared groups (`recount_between`).
//!
//! See docs/23-messages.md.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};

use laravel::crypt;
use laravel::db;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, invalid};
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::blocks::{self, Visibility};
use crate::actions::notifications::{self, About};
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
    /// Any id the client picks for this message, so a retry after a lost answer is stored once.
    #[validate(max_length(64))]
    pub client_id: Option<String>,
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
    #[validate(bail, max_items(32), each(max_length(40)))]
    pub handles: Vec<String>,
    /// See `MessageForm::client_id`; for the first message of a one-to-one conversation.
    #[validate(max_length(64))]
    pub client_id: Option<String>,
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
    #[validate(bail, max_items(32), each(max_length(40)))]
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
    /// Whether this page continues an earlier one (it was asked for with `before`), so the page
    /// adds it below what it shows rather than starting again.
    pub continues: bool,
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
    /// A one-to-one conversation a block stands in, so nobody can write in it. No reason is given:
    /// the person blocked isn't told which of them did it, or that it was a block.
    pub closed: bool,
    pub read_receipts: bool,
    /// Oldest first.
    pub messages: Vec<MessageCard>,
    /// Where older messages start, when there are any.
    pub next: Option<i64>,
    /// With `after`: more newer messages wait than one answer carries, so load the newest page
    /// instead.
    pub more: bool,
    /// Which messages this answer carries: the `newest` page, the page `before` a message, or
    /// those `after` one. A page with several requests in flight folds each in by this, not by
    /// the order the answers happen to arrive in.
    pub window: &'static str,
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

    // A block either way hides them like anyone else who can't be messaged. A mute doesn't:
    // someone looked up by name is someone the asker went looking for.
    let visibility = Visibility::of(Some(asker)).await?;
    let hidden = visibility.everywhere();
    let found = db::query!(
        "SELECT id, handle FROM users WHERE handle = ANY(string_to_array({list}, ',')) AND id <> {asker} \
         AND onboarded_at IS NOT NULL AND banned_at IS NULL \
         AND (suspended_until IS NULL OR suspended_until <= (now() AT TIME ZONE 'UTC')) \
         AND id <> ALL(string_to_array({hidden}, ',')::bigint[])"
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
    // `attempt` checks and counts in one step, so requests sent in parallel can't all slip
    // under the limit.
    for (key, limit) in &limits {
        for _ in 0..n {
            if rate_limit::attempt(key, *limit).await?.is_err() {
                return Err(InvalidInput::new()
                    .with(
                        field,
                        "You've sent a lot of message requests. Try again later, or ask them to follow you first.",
                    )
                    .into());
            }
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

/// Signals go out once the transaction commits. If one can't be queued then, the change is still
/// saved, so the fan mustn't see an error and send it again: log it and answer as though it went.
fn saved<T>(result: laravel::Result<T>, fallback: impl FnOnce() -> T) -> laravel::Result<T> {
    match result {
        Err(error) if error.is::<db::AfterCommitError>() => {
            tracing::warn!("A messages signal wasn't sent: {error}");
            Ok(fallback())
        }
        other => other,
    }
}

/// Whether someone other than `sender` in this conversation hasn't accepted it: a request that's
/// waiting, or one that was declined, which reads exactly the same.
async fn waiting_on(conversation_id: i64, sender: i64) -> laravel::Result<bool> {
    Ok(db::query!(
        "SELECT EXISTS (SELECT 1 FROM conversation_members WHERE conversation_id = {conversation_id} \
             AND user_id <> {sender} AND status <> 'active')"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}

/// Whether a block stands between `sender` and the other person in a one-to-one conversation.
async fn blocked_pair(conversation_id: i64, sender: i64) -> laravel::Result<bool> {
    let other = db::query!(
        "SELECT user_id FROM conversation_members WHERE conversation_id = {conversation_id} AND user_id <> {sender}"
    )
    .scalar::<i64>()
    .await?;

    Ok(match other {
        Some(other) => blocks::between(sender, other).await?,
        None => false,
    })
}

/// Who asked `fan` in: the other person in a one-to-one, or whoever invited them to a group.
async fn requester(conversation_id: i64, fan: i64) -> laravel::Result<Option<i64>> {
    db::query!(
        "SELECT asker FROM ( \
             SELECT CASE WHEN c.kind = 'direct' THEN ( \
                        SELECT o.user_id FROM conversation_members o \
                        WHERE o.conversation_id = c.id AND o.user_id <> {fan} LIMIT 1) \
                    ELSE m.invited_by END AS asker \
             FROM conversations c JOIN conversation_members m ON m.conversation_id = c.id AND m.user_id = {fan} \
             WHERE c.id = {conversation_id}) found \
         WHERE asker IS NOT NULL"
    )
    .scalar::<i64>()
    .await
}

/// Members who hear about a conversation: accepted, and with `requests`, those yet to answer.
/// Anyone a block stands between and `except` is left out, so typing, `message.sent` and message
/// notifications skip blocked pairs (`conversation.updated` in a group doesn't: `tell_updated`).
async fn audience(conversation_id: i64, except: i64, requests: bool) -> laravel::Result<Vec<i64>> {
    db::query!(
        "SELECT m.user_id FROM conversation_members m WHERE m.conversation_id = {conversation_id} \
         AND m.user_id <> {except} AND (m.status = 'active' OR ({requests} AND m.status = 'request')) \
         AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = {except} AND b.blocked_id = m.user_id) \
         AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = m.user_id AND b.blocked_id = {except}) \
         ORDER BY m.user_id"
    )
    .select_as::<i64>()
    .await
}

/// Tells the others that the conversation itself changed: its name, timer, members or roles. In a
/// group every member hears, blocked pairs included, because the change shows to all of them as an
/// event (see the module docs). A one-to-one conversation keeps to `audience`.
async fn tell_updated(conversation: &Conversation, except: i64, requests: bool) -> laravel::Result<()> {
    let id = conversation.id;
    let others = match conversation.is_group() {
        true => {
            db::query!(
                "SELECT user_id FROM conversation_members WHERE conversation_id = {id} AND user_id <> {except} \
             AND (status = 'active' OR ({requests} AND status = 'request')) ORDER BY user_id"
            )
            .select_as::<i64>()
            .await?
        }
        false => audience(id, except, requests).await?,
    };
    Signal::new("conversation.updated", others, json!({ "conversation_id": id }))
        .dispatch()
        .await?;

    Ok(())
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
pub async fn start_direct(sender: &User, to: &str, body: &str, client_id: Option<&str>) -> laravel::Result<i64> {
    let body = clean_body(body, "body")?;
    let found = reachable(&[to.to_owned()], sender.id).await?;
    let Some(&recipient) = found.values().next() else {
        invalid!(to => UNREACHABLE);
    };

    let key = format!("{}:{}", sender.id.min(recipient), sender.id.max(recipient));
    let existing = db::query!("SELECT id FROM conversations WHERE direct_key = {key}")
        .scalar::<i64>()
        .await?;
    let followed = match existing {
        Some(_) => true,
        None => follows(recipient, sender.id).await?,
    };
    if !followed {
        spend_requests(sender.id, 1, "to").await?;
    }
    let sender_id = sender.id;
    let status = if followed { "active" } else { "request" };
    let started = AtomicI64::new(0);

    // One transaction from the conversation to its first message, so a failure between them can't
    // leave an empty request behind. The helpers' own transactions become savepoints inside it.
    let result = db::transaction(async |_| {
        let conversation_id = match existing {
            Some(id) => id,
            None => {
                let id = db::query!(
                    "INSERT INTO conversations (kind, direct_key, created_by, members_count, created_at, updated_at) \
                     VALUES ('direct', {key}, {sender_id}, 2, now(), now()) \
                     ON CONFLICT (direct_key) WHERE direct_key IS NOT NULL DO NOTHING RETURNING id"
                )
                .scalar::<i64>()
                .await?;
                match id {
                    Some(id) => {
                        db::query!(
                            "INSERT INTO conversation_members (conversation_id, user_id, role, status, accepted_at) \
                             VALUES ({id}, {sender_id}, 'member', 'active', now()), \
                                    ({id}, {recipient}, 'member', {status}, CASE WHEN {status} = 'active' THEN now() END)"
                        )
                        .insert()
                        .await?;
                        id
                    }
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
        if let Some(member) = member(conversation_id, sender_id).await?
            && (member.is_request() || member.status == "declined")
        {
            accept(&conversation, sender).await?;
        }
        send_clean(&conversation, sender, body.clone(), client_id).await?;
        started.store(conversation_id, Ordering::Relaxed);

        Ok(conversation_id)
    })
    .await;

    saved(result, || started.load(Ordering::Relaxed))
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

    let made = AtomicI64::new(0);
    let result = db::transaction(async |_| {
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
        let added = all_of(&joining, &requests);
        notifications::notify_all(&added, creator, About::GroupAdded { conversation_id: id }).await?;
        Signal::new("conversation.added", added, json!({ "conversation_id": id }))
            .dispatch()
            .await?;

        made.store(id, Ordering::Relaxed);

        Ok(id)
    })
    .await;

    saved(result, || made.load(Ordering::Relaxed))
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
         WHERE conversation_id = {conversation_id} AND status = 'active'"
    )
    .update()
    .await?;

    Ok(id)
}

/// Sends a message as `sender`, who must be a member. Answering a request accepts it.
pub async fn send(
    conversation: &Conversation,
    sender: &User,
    body: &str,
    client_id: Option<&str>,
) -> laravel::Result<i64> {
    let body = clean_body(body, "body")?;
    let member = open(conversation, sender).await?;
    if member.is_request() {
        accept(conversation, sender).await?;
    }

    send_clean(conversation, sender, body, client_id).await
}

async fn send_clean(
    conversation: &Conversation,
    sender: &User,
    body: String,
    client_id: Option<&str>,
) -> laravel::Result<i64> {
    let (id, sender_id, group) = (conversation.id, sender.id, conversation.is_group());
    let encrypted = crypt::encrypt_string(&body)?;
    let receipts = read_receipts(sender_id).await?;
    let client_id = client_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let sent = AtomicI64::new(0);

    let result = db::transaction(async |_| {
        lock(id).await?;
        let Some(me) = member(id, sender_id).await? else {
            return Err(laravel::abort(404));
        };
        if !me.is_active() {
            return Err(laravel::abort(404));
        }
        // A retry of a send whose answer was lost: the message is already here.
        if let Some(client_id) = &client_id
            && let Some(existing) = db::query!(
                "SELECT id FROM messages WHERE conversation_id = {id} AND user_id = {sender_id} \
                 AND client_id = {client_id}"
            )
            .scalar::<i64>()
            .await?
        {
            sent.store(existing, Ordering::Relaxed);
            return Ok(existing);
        }
        if let Some(reason) = send_block(id, group, sender_id).await? {
            return Err(InvalidInput::new().with("body", reason).into());
        }
        let waiting = !group && waiting_on(id, sender_id).await?;
        // A block either way closes a direct conversation to new messages, from both sides, as if
        // it weren't there. Asked under the conversation's lock, after the block's own commit.
        if !group && blocked_pair(id, sender_id).await? {
            return Err(laravel::abort(404));
        }

        let message_id = db::query!(
            "INSERT INTO messages (conversation_id, user_id, kind, body, expires_at, created_at, client_id) \
             SELECT {id}, {sender_id}, 'text', {encrypted}, now() + make_interval(secs => disappear_after), now(), \
                    {client_id} \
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
        // Someone invited to a group hasn't agreed to hear from it: their invitation keeps its one
        // unread and its place, however much the group says. A one-to-one request moves and counts,
        // and the cap keeps that to three. In a group, a member a block stands between and the
        // sender never sees this message, so their row doesn't move or count it either.
        db::query!(
            "UPDATE conversation_members SET activity_id = {message_id}, \
                 unread_count = unread_count + CASE WHEN user_id = {sender_id} THEN 0 ELSE 1 END, \
                 read_message_id = CASE WHEN user_id = {sender_id} THEN {message_id} ELSE read_message_id END, \
                 seen_message_id = CASE WHEN user_id = {sender_id} AND {receipts} THEN {message_id} \
                                   ELSE seen_message_id END, \
                 waiting_sent = waiting_sent + CASE WHEN user_id = {sender_id} AND {waiting} THEN 1 ELSE 0 END \
             WHERE conversation_id = {id} AND (status = 'active' OR (status = 'request' AND NOT {group})) \
             AND (NOT {group} OR user_id = {sender_id} OR NOT EXISTS (SELECT 1 FROM blocks b \
                 WHERE (b.blocker_id = {sender_id} AND b.blocked_id = user_id) \
                    OR (b.blocker_id = user_id AND b.blocked_id = {sender_id})))"
        )
        .update()
        .await?;

        let recipients = audience(id, sender_id, !group).await?;
        // One group per conversation in the bell, never the text (track A).
        notifications::notify_all(&recipients, sender, About::Message { conversation_id: id }).await?;
        Signal::new(
            "message.sent",
            recipients,
            json!({ "conversation_id": id, "message_id": message_id }),
        )
        .dispatch()
        .await?;
        sent.store(message_id, Ordering::Relaxed);

        Ok(message_id)
    })
    .await;

    saved(result, || sent.load(Ordering::Relaxed))
}

/// Why `sender` can't write here right now: a direct conversation whose other person hasn't
/// accepted, once three messages are waiting. Declining reads exactly like not answering yet. The
/// count is kept on the sender's row, so messages that disappeared still count.
async fn send_block(conversation_id: i64, group: bool, sender: i64) -> laravel::Result<Option<&'static str>> {
    if group || !waiting_on(conversation_id, sender).await? {
        return Ok(None);
    }
    let sent = db::query!(
        "SELECT waiting_sent::bigint FROM conversation_members \
         WHERE conversation_id = {conversation_id} AND user_id = {sender}"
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
    let (id, reader_id, group) = (conversation.id, reader.id, conversation.is_group());
    let receipts = me.is_active() && read_receipts(reader_id).await?;
    let left = AtomicI64::new(i64::from(me.unread_count));

    let result = db::transaction(async |_| {
        // The reader's row first: a send committing right now either finishes before the count
        // below or waits for this write, so its +1 is never overwritten with a stale 0.
        let Some(now) = db::query!(
            "SELECT user_id, role, status, visible_from, read_message_id, seen_message_id, unread_count \
             FROM conversation_members WHERE conversation_id = {id} AND user_id = {reader_id} FOR UPDATE"
        )
        .select_as::<Member>()
        .await?
        .into_iter()
        .next() else {
            return Err(laravel::abort(404));
        };
        // Never past the newest message, read now rather than from the page's copy, which the
        // sweep may have moved since.
        let newest = db::query!("SELECT coalesce(last_message_id, 0) FROM conversations WHERE id = {id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        let upto = message_id.min(newest).max(now.read_message_id);
        if upto == now.read_message_id && now.unread_count == 0 {
            return Ok(0);
        }
        let from = now.visible_from;
        // What's left: text from others after this point that the reader can see. A banned
        // author's messages are hidden from the page, so they don't count either, and nor in a
        // group does text from someone a block stands between and the reader.
        let unread = db::query!(
            "SELECT count(*)::int FROM messages msg WHERE msg.conversation_id = {id} AND msg.id > {upto} \
             AND msg.id > {from} AND msg.kind = 'text' AND msg.user_id IS DISTINCT FROM {reader_id} \
             AND (msg.expires_at IS NULL OR msg.expires_at > now()) \
             AND NOT EXISTS (SELECT 1 FROM users u WHERE u.id = msg.user_id AND u.banned_at IS NOT NULL) \
             AND (NOT {group} OR NOT EXISTS (SELECT 1 FROM blocks b \
                 WHERE (b.blocker_id = {reader_id} AND b.blocked_id = msg.user_id) \
                    OR (b.blocker_id = msg.user_id AND b.blocked_id = {reader_id})))"
        )
        .scalar::<i32>()
        .await?
        .unwrap_or(0);
        db::query!(
            "UPDATE conversation_members SET read_message_id = {upto}, unread_count = {unread}, \
                 seen_message_id = CASE WHEN {receipts} THEN greatest(seen_message_id, {upto}) ELSE seen_message_id END \
             WHERE conversation_id = {id} AND user_id = {reader_id}"
        )
        .update()
        .await?;
        if receipts && upto > now.seen_message_id {
            // No receipts between a blocked pair in a group, either way.
            let watchers = db::query!(
                "SELECT m.user_id FROM conversation_members m JOIN users u ON u.id = m.user_id \
                 WHERE m.conversation_id = {id} AND m.user_id <> {reader_id} AND m.status = 'active' \
                 AND u.read_receipts \
                 AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = {reader_id} AND b.blocked_id = m.user_id) \
                 AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = m.user_id AND b.blocked_id = {reader_id}) \
                 ORDER BY m.user_id"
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
        // Caught up here, so the bell's line about this conversation is read too (track A).
        if unread == 0 {
            notifications::read_conversation(reader_id, id).await?;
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
        left.store(i64::from(unread), Ordering::Relaxed);

        Ok(unread)
    })
    .await;

    saved(result, || left.load(Ordering::Relaxed) as i32)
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
    // A request from someone the fan has since blocked, or who blocked them, can't be accepted:
    // it's hidden from the requests folder, and here it answers 404 as if it were gone.
    if let Some(from) = requester(id, fan_id).await?
        && blocks::between(fan_id, from).await?
    {
        return Err(laravel::abort(404));
    }

    let result = db::transaction(async |_| {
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
            // The last admin may have left while everyone else was still invited.
            ensure_admin(id).await?;
        } else {
            // Whoever asked learns they may write again: the conversation moves up their inbox,
            // and the pulse an app without a live connection polls changes.
            post_event(id, fan_id, json!({ "type": "accepted" })).await?;
        }
        tell_updated(conversation, fan_id, false).await?;

        Ok(())
    })
    .await;

    saved(result, || ())
}

/// Makes the longest-standing accepted member an admin when a group has none.
async fn ensure_admin(id: i64) -> laravel::Result<()> {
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

    Ok(())
}

/// Declines a request. It leaves the requests folder; whoever sent it isn't told.
pub async fn decline(conversation: &Conversation, fan: &User) -> laravel::Result<()> {
    let me = open(conversation, fan).await?;
    if !me.is_request() {
        return Err(laravel::abort(404));
    }
    let (id, fan_id, group) = (conversation.id, fan.id, conversation.is_group());

    db::transaction(async |_| {
        lock(id).await?;
        db::query!(
            "UPDATE conversation_members SET status = 'declined', unread_count = 0, left_at = now() \
             WHERE conversation_id = {id} AND user_id = {fan_id} AND status = 'request'"
        )
        .update()
        .await?;
        // A one-to-one conversation still counts two people, as it did while the request waited,
        // so the person who asked sees nothing change.
        if group {
            recount_members(id).await?;
        }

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

    let result = db::transaction(async |_| {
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
        ensure_admin(id).await?;
        recount_members(id).await?;
        post_event(id, fan_id, json!({ "type": "left" })).await?;
        tell_updated(conversation, fan_id, false).await?;

        Ok(())
    })
    .await;

    saved(result, || ())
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
    let already = in_group(id, &people).await?;
    let people: Vec<i64> = people.into_iter().filter(|id| !already.contains(id)).collect();
    if people.is_empty() {
        invalid!(handles => "They're already in the group.");
    }
    let (mut requests, mut joining) = split_by_follow(adder.id, &people).await?;
    // Someone who left, declined or was removed comes back only by accepting. Following the admin
    // isn't enough, or leaving a group wouldn't hold.
    let list = people.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let returning = db::query!(
        "SELECT user_id FROM conversation_members WHERE conversation_id = {id} \
         AND user_id = ANY(string_to_array({list}, ',')::bigint[]) AND status IN ('left', 'declined', 'removed')"
    )
    .select_as::<i64>()
    .await?;
    joining.retain(|person| match returning.contains(person) {
        true => {
            requests.push(*person);
            false
        }
        false => true,
    });
    requests.sort_unstable();
    spend_requests(adder.id, requests.len() as u32, "handles").await?;
    let adder_id = adder.id;

    let result = db::transaction(async |_| {
        lock(id).await?;
        // Again under the lock: two admins adding the same person at once add them once.
        let already = in_group(id, &people).await?;
        let joining: Vec<i64> = joining.iter().copied().filter(|id| !already.contains(id)).collect();
        let requests: Vec<i64> = requests.iter().copied().filter(|id| !already.contains(id)).collect();
        if joining.is_empty() && requests.is_empty() {
            invalid!(handles => "They're already in the group.");
        }
        let total = db::query!(
            "SELECT count(*) FROM conversation_members WHERE conversation_id = {id} AND status IN ('active', 'request')"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        if total + (joining.len() + requests.len()) as i64 > MAX_MEMBERS {
            invalid!(handles => "A group holds up to 32 people.");
        }
        let mut last = 0;
        for person in joining.iter().chain(&requests) {
            last = post_event(id, adder_id, json!({ "type": "added", "target": person })).await?;
        }
        add_rows(id, adder_id, &joining, &requests, last).await?;
        recount_members(id).await?;
        let added = all_of(&joining, &requests);
        notifications::notify_all(&added, adder, About::GroupAdded { conversation_id: id }).await?;
        Signal::new("conversation.added", added, json!({ "conversation_id": id }))
            .dispatch()
            .await?;
        tell_updated(conversation, adder_id, false).await?;

        Ok(())
    })
    .await;

    saved(result, || ())
}

/// Which of `people` are in the group now, accepted or invited.
async fn in_group(id: i64, people: &[i64]) -> laravel::Result<Vec<i64>> {
    if people.is_empty() {
        return Ok(Vec::new());
    }
    let list = people.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    db::query!(
        "SELECT user_id FROM conversation_members WHERE conversation_id = {id} \
         AND user_id = ANY(string_to_array({list}, ',')::bigint[]) AND status IN ('active', 'request')"
    )
    .select_as::<i64>()
    .await
}

/// An admin removes someone from a group. Their open page closes at once.
pub async fn remove_member(conversation: &Conversation, admin_user: &User, target: &User) -> laravel::Result<()> {
    admin(conversation, admin_user).await?;
    if target.id == admin_user.id {
        return leave(conversation, admin_user).await;
    }
    let (id, admin_id, target_id) = (conversation.id, admin_user.id, target.id);

    let result = db::transaction(async |_| {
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
        tell_updated(conversation, admin_id, false).await?;

        Ok(())
    })
    .await;

    saved(result, || ())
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

    let result = db::transaction(async |_| {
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
        tell_updated(conversation, admin_id, false).await?;

        Ok(())
    })
    .await;

    saved(result, || ())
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
    // A timer is something both people agree to live with. Until the other person accepts, the
    // one asking can't set one, or post the events that come with it.
    if disappear.is_some() && !conversation.is_group() && waiting_on(id, fan_id).await? {
        invalid!(disappearing => "You can set a timer once they accept your request.");
    }

    #[derive(db::FromRow)]
    struct Current {
        name: Option<String>,
        disappear_after: Option<i32>,
    }

    let result = db::transaction(async |_| {
        // Read under the lock, so two identical saves at the same moment post one event.
        let current = db::query!("SELECT name, disappear_after FROM conversations WHERE id = {id} FOR UPDATE")
            .select_as::<Current>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;
        let old_name = current.name.and_then(|cipher| crypt::decrypt_string(&cipher).ok());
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
            && seconds != current.disappear_after
        {
            db::query!("UPDATE conversations SET disappear_after = {seconds}, updated_at = now() WHERE id = {id}")
                .update()
                .await?;
            post_event(id, fan_id, json!({ "type": "timer", "seconds": seconds })).await?;
            changed = true;
        }
        if changed {
            tell_updated(conversation, fan_id, true).await?;
        }

        Ok(())
    })
    .await;

    saved(result, || ())
}

/// What `fan` has unread, for the badge on every page. The pulse's own numbers, so the badge, the
/// list and the pulse an app polls can never disagree.
pub async fn unread(fan_id: i64) -> laravel::Result<Unread> {
    Ok(pulse(fan_id).await?.unread)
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
        "accepted" => format!("{actor} accepted the request"),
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
    let continues = before.is_some();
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

    // The newest message each person may see: after they joined, not yet disappeared, not from a
    // banned author, and no newer than their own place in the list (an invitation to a group stays
    // the invitation until it's accepted).
    // In a group, text from someone a block stands between and the fan isn't a preview either (see
    // the module docs).
    // With `requests`, a request from someone a block stands between and the fan is hidden: the
    // other person in a one-to-one, whoever invited them to a group. The row stays, so unblocking
    // brings it back.
    let visibility = Visibility::of(Some(fan_id)).await?;
    let hidden = visibility.everywhere();
    let mut rows = db::query!(
        "SELECT c.id, c.kind, c.name, c.members_count, c.disappear_after, m.unread_count, m.activity_id, \
                l.id AS last_id, l.user_id AS last_author, l.kind AS last_kind, l.body AS last_body, \
                l.event::text AS last_event, l.created_at AS last_at \
         FROM conversation_members m JOIN conversations c ON c.id = m.conversation_id \
         LEFT JOIN LATERAL (SELECT msg.id, msg.user_id, msg.kind, msg.body, msg.event, msg.created_at \
             FROM messages msg WHERE msg.conversation_id = c.id AND msg.id > m.visible_from \
             AND msg.id <= m.activity_id AND (msg.expires_at IS NULL OR msg.expires_at > now()) \
             AND (msg.kind = 'event' OR NOT EXISTS ( \
                 SELECT 1 FROM users u WHERE u.id = msg.user_id AND u.banned_at IS NOT NULL)) \
             AND (c.kind = 'direct' OR msg.kind = 'event' OR msg.user_id IS NULL \
                  OR msg.user_id <> ALL(string_to_array({hidden}, ',')::bigint[])) \
             ORDER BY msg.id DESC LIMIT 1) l ON true \
         WHERE m.user_id = {fan_id} AND m.status = {status} AND m.activity_id < {before} \
         AND (NOT {requests} OR NOT EXISTS (SELECT 1 FROM conversation_members o \
             WHERE o.conversation_id = c.id AND o.user_id <> {fan_id} \
             AND (c.kind = 'direct' OR o.user_id = m.invited_by) \
             AND o.user_id = ANY(string_to_array({hidden}, ',')::bigint[]))) \
         ORDER BY m.activity_id DESC, m.conversation_id DESC LIMIT {LIST_PAGE} + 1"
    )
    .select_as::<Row>()
    .await?;

    let next = (rows.len() as i64 > LIST_PAGE).then(|| {
        rows.truncate(LIST_PAGE as usize);
        rows.last().map_or(0, |row| row.activity_id)
    });

    // The other people in each conversation, accepted first, for titles and avatars. In a
    // one-to-one conversation that's the other person whatever they did: someone who declined
    // still shows, so declining looks exactly like not answering.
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
                 SELECT cm.conversation_id, cm.user_id, row_number() OVER ( \
                     PARTITION BY cm.conversation_id ORDER BY (cm.status = 'active') DESC, cm.joined_at, cm.user_id) AS n \
                 FROM conversation_members cm JOIN conversations cc ON cc.id = cm.conversation_id \
                 WHERE cm.conversation_id = ANY(string_to_array({ids}, ',')::bigint[]) AND cm.user_id <> {fan_id} \
                 AND (cm.status IN ('active', 'request') OR (cc.kind = 'direct' AND cm.status = 'declined')) \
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
                // An event's description already names who did it ("Kai renamed the group"), so
                // only a text carries an author for the client to put in front.
                let (text, author) = match row.last_kind.as_deref() {
                    Some("text") => (
                        decrypt(row.last_body.clone())
                            .map(|text| snippet(&text))
                            .unwrap_or_default(),
                        author,
                    ),
                    _ => {
                        let event = row
                            .last_event
                            .as_deref()
                            .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                            .unwrap_or(Value::Null);
                        let actor = author.as_deref().unwrap_or("Someone");
                        (describe(&event, actor, &names).description, None)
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
        continues,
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
    let (direct, group) = (!conversation.is_group(), conversation.is_group());
    // In a group, text from someone a block stands between and the fan is left out, both ways (see the
    // module docs); a direct conversation between them is closed instead and keeps its past.
    let visibility = Visibility::of(Some(fan_id)).await?;
    let hidden = visibility.everywhere();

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
                 AND (NOT {group} OR msg.kind = 'event' OR u.id IS NULL \
                      OR u.id <> ALL(string_to_array({hidden}, ',')::bigint[])) \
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
                 AND (NOT {group} OR msg.kind = 'event' OR u.id IS NULL \
                      OR u.id <> ALL(string_to_array({hidden}, ',')::bigint[])) \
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
         WHERE m.conversation_id = {id} AND (m.status IN ('active', 'request') OR ({direct} AND m.status = 'declined')) \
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
    // None pass between two people a block stands between, as in `read`'s signal.
    let seen = match my_receipts && me.is_active() {
        true => member_rows
            .iter()
            .filter(|row| row.user_id != fan_id && row.status == "active" && row.read_receipts)
            .filter(|row| row.seen_message_id > 0 && !visibility.hides(row.user_id))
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
                // Only the person who asked can see a declined one-to-one conversation, and to
                // them it reads as still waiting.
                status: match row.status.as_str() {
                    "declined" => "request".to_owned(),
                    status => status.to_owned(),
                },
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
    let closed = direct
        && member_rows
            .iter()
            .any(|row| row.user_id != fan_id && visibility.hides(row.user_id));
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
        closed,
        read_receipts: my_receipts,
        messages,
        next,
        more,
        window: match window {
            Window::Before(None) => "newest",
            Window::Before(Some(_)) => "before",
            Window::After(_) => "after",
        },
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

    // A request from someone a block stands between isn't listed (see `list`), so it isn't counted:
    // the other person in a one-to-one, whoever invited the fan to a group.
    let row = db::query!(
        "SELECT coalesce(sum(m.activity_id), 0)::bigint AS activity, count(*) AS conversations, \
                count(*) FILTER (WHERE m.status = 'request') AS requests, \
                coalesce(sum(m.unread_count) FILTER (WHERE m.status = 'active'), 0)::bigint AS inbox, \
                count(*) FILTER (WHERE m.status = 'request' AND m.unread_count > 0 AND NOT EXISTS ( \
                    SELECT 1 FROM conversation_members o JOIN conversations c ON c.id = o.conversation_id \
                    JOIN blocks b ON (b.blocker_id = {fan_id} AND b.blocked_id = o.user_id) \
                                  OR (b.blocker_id = o.user_id AND b.blocked_id = {fan_id}) \
                    WHERE o.conversation_id = m.conversation_id AND o.user_id <> {fan_id} \
                    AND (c.kind = 'direct' OR o.user_id = m.invited_by))) AS waiting \
         FROM conversation_members m WHERE m.user_id = {fan_id} AND m.status IN ('active', 'request')"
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
                     SELECT id FROM messages WHERE expires_at <= now() \
                     AND NOT EXISTS (SELECT 1 FROM reported_messages r WHERE r.message_id = messages.id) \
                     ORDER BY expires_at LIMIT 1000 FOR UPDATE SKIP LOCKED) RETURNING conversation_id) \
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
            // Locked in id order before recounting, so a send committing meanwhile isn't
            // overwritten with older numbers.
            db::query!(
                "SELECT id FROM conversations WHERE id = ANY(string_to_array({list}, ',')::bigint[]) \
                 ORDER BY id FOR UPDATE"
            )
            .select_as::<i64>()
            .await?;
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
            // A group invitation keeps its one unread: it counts the invitation, not messages.
            recount(&list, "", true).await?;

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

/// Recounts what's unread for members of the conversations in `list` (ids, comma-separated):
/// everyone in them, or with `people`, only those fans; with `shrinking`, only those with some
/// unread left, for when messages have only gone. The same rule `read` counts by: text from
/// others after the member's read position that they can see, so not disappeared, not by a banned
/// author and, in a group, not by someone a block stands between and them. A group invitation
/// keeps its one unread: it counts the invitation, not messages.
async fn recount(list: &str, people: &str, shrinking: bool) -> laravel::Result<u64> {
    db::query!(
        "UPDATE conversation_members m SET unread_count = ( \
             SELECT count(*) FROM messages msg WHERE msg.conversation_id = m.conversation_id \
             AND msg.id > m.read_message_id AND msg.id > m.visible_from AND msg.kind = 'text' \
             AND msg.user_id IS DISTINCT FROM m.user_id \
             AND (msg.expires_at IS NULL OR msg.expires_at > now()) \
             AND NOT EXISTS (SELECT 1 FROM users u WHERE u.id = msg.user_id AND u.banned_at IS NOT NULL) \
             AND (c.kind = 'direct' OR NOT EXISTS (SELECT 1 FROM blocks b \
                 WHERE (b.blocker_id = m.user_id AND b.blocked_id = msg.user_id) \
                    OR (b.blocker_id = msg.user_id AND b.blocked_id = m.user_id)))) \
         FROM conversations c \
         WHERE c.id = m.conversation_id AND m.conversation_id = ANY(string_to_array({list}, ',')::bigint[]) \
         AND ({people} = '' OR m.user_id = ANY(string_to_array({people}, ',')::bigint[])) \
         AND (NOT {shrinking} OR m.unread_count > 0) \
         AND (m.status = 'active' OR (m.status = 'request' AND c.kind = 'direct'))"
    )
    .update()
    .await
}

/// Puts right the unread counts of two fans in the groups they share, after a block between them
/// starts or ends: their text to each other leaves or comes back (see the module docs). Call it in
/// the transaction that writes the block.
pub async fn recount_between(a: i64, b: i64) -> laravel::Result<()> {
    let shared = db::query!(
        "SELECT m.conversation_id FROM conversation_members m \
         JOIN conversation_members o ON o.conversation_id = m.conversation_id AND o.user_id = {b} \
         JOIN conversations c ON c.id = m.conversation_id AND c.kind = 'group' \
         WHERE m.user_id = {a} ORDER BY m.conversation_id"
    )
    .select_as::<i64>()
    .await?;
    if shared.is_empty() {
        return Ok(());
    }
    let list = shared.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    // Locked in id order, as the sweep does, so a send committing meanwhile isn't overwritten.
    db::query!(
        "SELECT id FROM conversations WHERE id = ANY(string_to_array({list}, ',')::bigint[]) ORDER BY id FOR UPDATE"
    )
    .select_as::<i64>()
    .await?;
    recount(&list, &format!("{a},{b}"), false).await?;

    Ok(())
}

/// People `fan` follows who may be messaged, most recently followed first, for the composer.
pub async fn contacts(fan_id: i64) -> laravel::Result<Vec<Person>> {
    // Blocking ends a follow, so this is a second fence: nobody a block stands between, either way.
    let visibility = Visibility::of(Some(fan_id)).await?;
    let hidden = visibility.everywhere();
    let rows = db::query!(
        "SELECT u.id, u.name, u.handle, u.avatar_path, u.verified_at IS NOT NULL AS verified \
         FROM follows f JOIN users u ON u.id = f.followee_id \
         WHERE f.follower_id = {fan_id} AND u.onboarded_at IS NOT NULL AND u.banned_at IS NULL \
         AND (u.suspended_until IS NULL OR u.suspended_until <= (now() AT TIME ZONE 'UTC')) \
         AND u.id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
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
