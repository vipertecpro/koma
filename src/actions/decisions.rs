//! Decisions: what staff decide about a reported post, comment or fan.
//!
//! - **One transaction.** The open reports are locked, the outcome is applied (a removal, a
//!   suspension, a ban), the decision is written, the reports are closed against it and the audit
//!   entry is recorded together. If any step fails, none of it happened.
//! - **The database settles races.** Two moderators deciding the same thing at once both ask for
//!   its open reports `FOR UPDATE`; the second waits, then finds none open and is told someone
//!   else decided first. Nothing is applied twice.
//! - **Ranks.** Only staff who outrank the fan a report is about may decide it, so nobody decides
//!   about their peers, their seniors or themselves (see `DeskPolicy::decide_report`).
//! - **Who hears what.** The reporter hears "removed", "action taken" or "no rule broken", never
//!   who decided or which sanction. The fan it was about sees the outcome and the reason. Only
//!   staff see `decided_by`.
//!
//! See docs/17-the-proof-desk.md.

use std::collections::HashMap;

use laravel::db;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::actions::{audit, comments, moderation, post_pictures, posts, reports, rules};
use crate::models::{Comment, Post, Standing, User};
use crate::support::permission::{self, Permission};

/// What a report or a decision is about. The route takes it as its first segment, so anything
/// else is a 404 before a handler runs.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Post,
    Comment,
    User,
    /// A private message: decided like a profile (warn, suspend or ban), never removed, since only
    /// the conversation's members can read it.
    Message,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Post => "post",
            Kind::Comment => "comment",
            Kind::User => "user",
            Kind::Message => "message",
        }
    }
}

/// Every outcome, in the order the Proof desk offers them. `decisions_outcome_check` holds the
/// same list.
pub const OUTCOMES: [&str; 5] = ["dismissed", "removed", "warned", "suspended", "banned"];

/// The longest reason staff can give. It becomes a removed post's `removal_reason`, which holds 300.
pub const REASON_LIMIT: usize = 300;

/// A decision as the Proof desk sends it.
#[laravel::input]
#[validate(authenticated)]
pub struct DecisionForm {
    #[validate(required, one_of("dismissed", "removed", "warned", "suspended", "banned"))]
    pub outcome: String,
    #[validate(required, max_length(300))]
    pub reason: String,
    #[validate(required_if(outcome, "suspended"), min_value(1), max_value(365))]
    pub days: Option<i64>,
}

/// What deciding did.
pub enum Decided {
    Done,
    /// Someone else decided it first: its reports were already closed.
    Already,
}

/// The fan a reported thing belongs to, from its newest report. `None` when nothing was ever
/// reported about it, which the Proof desk answers with a 404.
pub async fn subject(kind: Kind, id: i64) -> laravel::Result<Option<User>> {
    let target_type = kind.as_str();
    let person = db::query!(
        "SELECT target_user_id FROM reports WHERE target_type = {target_type} AND target_id = {id} \
         ORDER BY id DESC LIMIT 1"
    )
    .scalar::<i64>()
    .await?;

    match person {
        Some(person) => User::find(person).await,
        None => Ok(None),
    }
}

/// Decides everything open about one thing. The caller has checked the staff member may (see
/// `desk::proofs::decide`).
pub async fn decide(
    staff: &User,
    kind: Kind,
    id: i64,
    person: &User,
    form: &DecisionForm,
    request: &Request,
) -> laravel::Result<Decided> {
    let outcome = form.outcome.as_str();
    let reason = form.reason.trim();

    if reason.is_empty() {
        invalid!(reason => "Say why. The fan it's about reads this.");
    }
    if outcome == "removed" && kind == Kind::User {
        invalid!(outcome => "A profile can't be removed. Warn, suspend or ban instead.");
    }
    if outcome == "removed" && kind == Kind::Message {
        invalid!(outcome => "A message can't be removed. Warn, suspend or ban instead.");
    }
    if outcome == "removed" && !exists(kind, id).await? {
        invalid!(outcome => "Its author deleted it already, so there's nothing to remove.");
    }

    let days = match outcome {
        "suspended" => Some(form.days.unwrap_or(1)),
        _ => None,
    };
    let (target_type, person_id) = (kind.as_str(), person.id);

    let applied = db::transaction(async |_| {
        let open = db::query!(
            "SELECT id FROM reports WHERE target_type = {target_type} AND target_id = {id} AND status = 'open' \
             ORDER BY id FOR UPDATE"
        )
        .select_as::<i64>()
        .await?;
        if open.is_empty() {
            return Ok(None);
        }

        let (mut taken_down, mut released) = (None, None);
        match outcome {
            // Something the rules held goes up when a moderator finds nothing wrong, or only warns.
            "dismissed" | "warned" => released = rules::release(kind, id).await?,
            "removed" => taken_down = take_down(staff, kind, id, reason).await?,
            "suspended" => {
                moderation::suspend(person_id, days.unwrap_or(1), reason).await?;
                taken_down = take_down(staff, kind, id, reason).await?;
            }
            "banned" => {
                moderation::ban(person_id, reason).await?;
                taken_down = take_down(staff, kind, id, reason).await?;
            }
            _ => {}
        }

        let (decision, closed) = record(staff, target_type, id, person_id, outcome, reason, days).await?;
        audit::record(
            staff,
            "report.decided",
            (target_type, id),
            json!({
                "decision_id": decision,
                "outcome": outcome,
                "reason": reason,
                "days": days,
                "reports": closed,
                "author_id": person_id,
            }),
            Some(request),
        )
        .await?;
        // track B: telling the reporters and the fan it was about goes here (track A builds notifications).

        Ok(Some((taken_down, released)))
    })
    .await?;

    let Some((taken_down, released)) = applied else {
        return Ok(Decided::Already);
    };

    // Moving files can't be undone by a transaction, so it happens once the decision stands.
    if let Some(post_id) = taken_down {
        post_pictures::withhold(&[post_id]).await?;
    }
    if let Some(post_id) = released {
        post_pictures::release(&[post_id]).await?;
    }
    if outcome == "banned" {
        post_pictures::withhold(&post_pictures::of_author(person_id).await?).await?;
    }

    Ok(Decided::Done)
}

/// Writes a decision and closes every open report about the same thing against it. Returns the
/// decision's id and how many reports it closed. Call it inside the transaction that applies the
/// outcome and writes the audit entry; The Desk's post, comment and person pages call it too, so
/// a direct removal, suspension or ban also answers whoever reported it.
pub async fn record(
    staff: &User,
    target_type: &str,
    target_id: i64,
    person_id: i64,
    outcome: &str,
    reason: &str,
    days: Option<i64>,
) -> laravel::Result<(i64, i64)> {
    let (staff_id, days) = (staff.id, days.map(|days| days.clamp(1, 365) as i32));
    let reason: String = reason.chars().take(500).collect();
    let decision = db::query!(
        "INSERT INTO decisions (target_type, target_id, target_user_id, outcome, reason, days, decided_by) \
         VALUES ({target_type}, {target_id}, {person_id}, {outcome}, {reason}, {days}, {staff_id}) RETURNING id"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or_default();
    let closed = db::query!(
        "UPDATE reports SET status = 'closed', closed_at = now(), decision_id = {decision} \
         WHERE target_type = {target_type} AND target_id = {target_id} AND status = 'open'"
    )
    .update()
    .await?;

    Ok((decision, closed as i64))
}

/// Marks the standing decisions with `outcome` about one thing as reversed, when staff restore a
/// post or comment.
pub async fn reverse(staff: &User, target_type: &str, target_id: i64, outcome: &str) -> laravel::Result<()> {
    let staff_id = staff.id;
    db::query!(
        "UPDATE decisions SET reversed_at = now(), reversed_by = {staff_id} \
         WHERE target_type = {target_type} AND target_id = {target_id} AND outcome = {outcome} AND reversed_at IS NULL"
    )
    .update()
    .await?;

    Ok(())
}

/// Marks a fan's standing suspensions or bans as reversed, when staff lift them.
pub async fn reverse_for(staff: &User, person_id: i64, outcome: &str) -> laravel::Result<()> {
    let staff_id = staff.id;
    db::query!(
        "UPDATE decisions SET reversed_at = now(), reversed_by = {staff_id} \
         WHERE target_user_id = {person_id} AND outcome = {outcome} AND reversed_at IS NULL"
    )
    .update()
    .await?;

    Ok(())
}

async fn exists(kind: Kind, id: i64) -> laravel::Result<bool> {
    Ok(match kind {
        Kind::Post => Post::find(id).await?.is_some(),
        Kind::Comment => Comment::find(id).await?.is_some(),
        Kind::User => User::find(id).await?.is_some(),
        Kind::Message => db::query!("SELECT EXISTS (SELECT 1 FROM messages WHERE id = {id})")
            .scalar::<bool>()
            .await?
            .unwrap_or(false),
    })
}

/// Removes a reported post or comment, if it still exists. Returns the post whose pictures must
/// leave the public disk.
async fn take_down(staff: &User, kind: Kind, id: i64, reason: &str) -> laravel::Result<Option<i64>> {
    let reason: String = reason.chars().take(REASON_LIMIT).collect();
    match kind {
        Kind::Post => match Post::find(id).await? {
            Some(post) => {
                posts::remove(staff, &post, &reason).await?;
                Ok(Some(post.id))
            }
            None => Ok(None),
        },
        Kind::Comment => {
            if let Some(comment) = Comment::find(id).await? {
                comments::remove(staff, &comment, &reason).await?;
            }
            Ok(None)
        }
        Kind::User | Kind::Message => Ok(None),
    }
}

/// A decision as staff see it in a fan's history: who decided is shown here, and only here.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct PastDecision {
    pub id: i64,
    pub target_type: String,
    pub target_id: i64,
    pub outcome: String,
    pub reason: String,
    pub days: Option<i32>,
    /// UTC, ISO 8601.
    pub decided: String,
    /// The staff member's handle, while their account exists.
    pub by: Option<String>,
    pub reversed: bool,
}

/// One open report on the case page: what and why, never who.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct CaseReport {
    pub id: i64,
    pub reason: String,
    pub note: Option<String>,
    pub excerpt: Option<String>,
    /// Filed by Koma's rules when they held it, not by a fan; the note names the rule.
    pub held: bool,
    /// UTC, ISO 8601.
    pub filed: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Person {
    pub id: i64,
    pub handle: String,
    pub name: String,
    /// "active", "suspended" or "banned".
    pub standing: &'static str,
}

/// Everything the Proof desk shows about one reported thing.
#[derive(Clone, Debug, Serialize)]
pub struct Case {
    pub target_type: &'static str,
    pub target_id: i64,
    pub person: Person,
    /// The text as it stands now. Staff see it even after a removal.
    pub content: Option<String>,
    /// Pictures on a post, which the Desk's post page shows.
    pub pictures: i64,
    /// Already taken down by staff, or held by the rules.
    pub removed: bool,
    /// Held by the rules and waiting for this decision: dismissing or warning puts it up.
    pub held: bool,
    /// Deleted by its author since it was reported.
    pub gone: bool,
    pub link: Option<String>,
    /// Open reports, oldest first.
    pub reports: Vec<CaseReport>,
    /// The latest decision about this thing, shown when nothing is open.
    pub latest: Option<PastDecision>,
    /// Decisions about the fan, newest first.
    pub history: Vec<PastDecision>,
    /// Open reports about anything of theirs.
    pub open_about_person: i64,
    /// Whether this staff member may decide, and why not.
    pub decidable: bool,
    pub why_not: Option<String>,
    /// Whether suspend and ban are on offer: they need "people.moderate" too.
    pub can_moderate_people: bool,
}

/// How many past decisions the case page lists.
const HISTORY_LIMIT: i64 = 10;

/// The case page for one reported thing, or `None` when nothing was ever reported about it.
pub async fn case(staff: &User, kind: Kind, id: i64) -> laravel::Result<Option<Case>> {
    let Some(person) = subject(kind, id).await? else {
        return Ok(None);
    };
    let target_type = kind.as_str();

    #[derive(db::FromRow)]
    struct Content {
        body: String,
        removed: bool,
        held: bool,
        post_id: i64,
        pictures: i64,
    }
    let content =
        match kind {
            Kind::Post => db::query!(
                "SELECT body, removed_at IS NOT NULL AS removed, held, id AS post_id, images_count::bigint AS pictures \
                 FROM posts WHERE id = {id}"
            )
            .select_one_as::<Content>()
            .await?,
            Kind::Comment => {
                db::query!(
                    "SELECT body, removed_at IS NOT NULL AS removed, held, post_id, 0::bigint AS pictures \
                 FROM comments WHERE id = {id}"
                )
                .select_one_as::<Content>()
                .await?
            }
            Kind::User | Kind::Message => None,
        };
    // A message's text stays out of the case: staff read it on The Desk's conversation page, where
    // the read is audited, and only while a report about it is open.
    let conversation = match kind {
        Kind::Message => {
            db::query!("SELECT conversation_id FROM messages WHERE id = {id}")
                .scalar::<i64>()
                .await?
        }
        _ => None,
    };
    let gone = match kind {
        Kind::User => false,
        Kind::Message => conversation.is_none(),
        Kind::Post | Kind::Comment => content.is_none(),
    };
    let link = match (kind, &content) {
        (Kind::Post, Some(found)) => Some(format!("/p/{}", found.post_id)),
        (Kind::Comment, Some(found)) => Some(format!("/p/{}#comments", found.post_id)),
        (Kind::User, _) => Some(format!("/@{}", person.handle)),
        (Kind::Message, _) => conversation.map(|conversation| format!("/desk/conversations/{conversation}")),
        _ => None,
    };
    let (text, removed, held, pictures) = match (kind, content) {
        (Kind::User, _) => (
            Some(match &person.bio {
                Some(bio) => format!("{} (@{})\n{}", person.name, person.handle, bio),
                None => format!("{} (@{})", person.name, person.handle),
            }),
            false,
            false,
            0,
        ),
        (_, Some(found)) => (Some(found.body), found.removed, found.held, found.pictures),
        (_, None) => (None, false, false, 0),
    };

    let open = db::query!(
        "SELECT id, reason, note, excerpt, held, \
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS filed \
         FROM reports WHERE target_type = {target_type} AND target_id = {id} AND status = 'open' ORDER BY id"
    )
    .select_as::<CaseReport>()
    .await?;
    let latest = match open.is_empty() {
        true => past(Some((target_type, id)), person.id, 1).await?.into_iter().next(),
        false => None,
    };
    let history = past(None, person.id, HISTORY_LIMIT).await?;

    let granted = permission::of(staff.id).await?;
    let (mine, theirs) = (permission::rank(staff.id).await?, permission::rank(person.id).await?);
    let why_not = match () {
        _ if staff.id == person.id => Some("This is about you, so someone else decides it.".to_owned()),
        _ if mine <= theirs => Some(format!("@{} holds a role at or above yours.", person.handle)),
        _ => None,
    };

    Ok(Some(Case {
        target_type,
        target_id: id,
        person: Person {
            id: person.id,
            handle: person.handle.clone(),
            name: person.name.clone(),
            standing: match person.standing() {
                Standing::Active => "active",
                Standing::Suspended => "suspended",
                Standing::Banned => "banned",
            },
        },
        content: text,
        pictures,
        removed,
        held,
        gone,
        link,
        reports: open,
        latest,
        history,
        open_about_person: reports::open_against(person.id).await?,
        decidable: why_not.is_none() && granted.contains(&Permission::ContentModerate),
        why_not,
        can_moderate_people: granted.contains(&Permission::PeopleModerate),
    }))
}

/// Past decisions about one thing, or about everything of one fan's, newest first.
async fn past(about: Option<(&str, i64)>, person_id: i64, limit: i64) -> laravel::Result<Vec<PastDecision>> {
    let (target_type, target_id) = about.unwrap_or(("", 0));
    let any = about.is_none();
    db::query!(
        "SELECT d.id, d.target_type, d.target_id, d.outcome, d.reason, d.days, \
                to_char(d.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS decided, \
                u.handle AS by, d.reversed_at IS NOT NULL AS reversed \
         FROM decisions d LEFT JOIN users u ON u.id = d.decided_by \
         WHERE d.target_user_id = {person_id} \
           AND ({any} OR (d.target_type = {target_type} AND d.target_id = {target_id})) \
         ORDER BY d.id DESC LIMIT {limit}"
    )
    .select_as::<PastDecision>()
    .await
}

/// Each staff member's rank, for marking which queued things the viewer may decide. Staff are a
/// handful of people, so one query for all of them beats one per queued thing.
pub async fn staff_ranks() -> laravel::Result<HashMap<i64, u8>> {
    #[derive(db::FromRow)]
    struct Held {
        user_id: i64,
        slug: String,
    }
    let mut ranks = HashMap::new();
    for held in db::query!("SELECT ru.user_id, r.slug FROM role_user ru JOIN roles r ON r.id = ru.role_id")
        .select_as::<Held>()
        .await?
    {
        let rank = ranks.entry(held.user_id).or_insert(0);
        *rank = (*rank).max(permission::role_rank(&held.slug));
    }

    Ok(ranks)
}

/// The first thing in the queue this staff member may decide, for "decide and go to the next".
pub async fn next_case(staff: &User) -> laravel::Result<Option<(String, i64)>> {
    Ok(reports::queue(staff)
        .await?
        .into_iter()
        .find(|item| item.decidable)
        .map(|item| (item.target_type, item.target_id)))
}

/// A decision about the signed-in fan, as they see it in Settings → Safety and the app: what,
/// the outcome and the reason, never who decided. Dismissed reports aren't listed; the fan was
/// never told about them.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct MyDecision {
    pub id: i64,
    pub target_type: String,
    pub target_id: i64,
    pub outcome: String,
    pub reason: String,
    pub days: Option<i32>,
    /// UTC, ISO 8601.
    pub decided: String,
    pub reversed: bool,
    /// The start of what it was about, while it exists.
    pub excerpt: Option<String>,
    /// Where to see it: the fan's own removed post stays visible to them, with the reason.
    pub link: Option<String>,
}

pub const MINE_PAGE: i64 = 30;

#[derive(Clone, Debug, Serialize)]
pub struct MyDecisions {
    pub decisions: Vec<MyDecision>,
    pub next: Option<i64>,
}

pub async fn mine(user_id: i64, before: Option<i64>) -> laravel::Result<MyDecisions> {
    let (before, limit) = (before.unwrap_or(i64::MAX), MINE_PAGE + 1);
    let mut decisions = db::query!(
        "SELECT d.id, d.target_type, d.target_id, d.outcome, d.reason, d.days, \
                to_char(d.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS decided, \
                d.reversed_at IS NOT NULL AS reversed, \
                CASE d.target_type \
                    WHEN 'post' THEN (SELECT left(p.body, 140) FROM posts p WHERE p.id = d.target_id) \
                    WHEN 'comment' THEN (SELECT left(c.body, 140) FROM comments c WHERE c.id = d.target_id) \
                END AS excerpt, \
                CASE d.target_type \
                    WHEN 'post' THEN (SELECT '/p/' || p.id FROM posts p WHERE p.id = d.target_id) \
                    WHEN 'comment' THEN (SELECT '/p/' || c.post_id || '#comments' FROM comments c WHERE c.id = d.target_id) \
                END AS link \
         FROM decisions d \
         WHERE d.target_user_id = {user_id} AND d.outcome <> 'dismissed' AND d.id < {before} \
         ORDER BY d.id DESC LIMIT {limit}"
    )
    .select_as::<MyDecision>()
    .await?;
    let next = match decisions.len() as i64 > MINE_PAGE {
        true => {
            decisions.truncate(MINE_PAGE as usize);
            decisions.last().map(|decision| decision.id)
        }
        false => None,
    };

    Ok(MyDecisions { decisions, next })
}
