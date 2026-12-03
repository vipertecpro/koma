//! Reports: a fan telling staff that a post, a comment or a profile breaks the guidelines.
//!
//! - **Generic target.** A report names a type and an id. Today that's a post, a comment or a
//!   fan; messages, listings and clubs join by adding a type here and to the table's check.
//! - **Only what you can see.** The target is looked up the way the reporter would read it, so a
//!   block, a ban or a removal gives the same 404 as something that doesn't exist. Nobody can use
//!   the report form to find out whether a hidden post is there.
//! - **One open report per fan per thing.** Reporting again says so instead of adding a row.
//! - **The reporter never learns who decides.** "Your reports" shows the reason, whether it's
//!   still open and, once decided, the outcome in three words, without a staff name.
//!
//! See docs/16-blocking-and-reports.md.

use laravel::db;
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::blocks;
use crate::actions::comments;
use crate::actions::conversation_desk;
use crate::actions::decisions;
use crate::actions::posts::{self, Reader};
use crate::models::{Standing, User};

/// Every reason a fan can pick, as `(key, label)`, in the order the form lists them. The table's
/// `reports_reason_check` and `REPORT_REASONS` in `packages/ui/src/components/Report.tsx` hold the same keys; a test keeps the
/// three in step.
pub const REASONS: [(&str, &str); 12] = [
    ("spoiler", "Unmarked spoiler"),
    ("spam", "Spam or scam"),
    ("harassment", "Harassment or bullying"),
    ("hate", "Hate speech"),
    ("sexual", "Sexual content"),
    ("child_safety", "Sexualises a minor"),
    ("violence", "Violence or threats"),
    ("self_harm", "Self-harm or suicide"),
    ("impersonation", "Pretending to be someone"),
    ("privacy", "Shares private information"),
    ("copyright", "Pirated episodes or stolen art"),
    ("other", "Something else"),
];

/// Reasons that go to the top of the queue whatever else is waiting.
pub const URGENT: [&str; 3] = ["child_safety", "self_harm", "violence"];

/// The longest note a reporter can add.
pub const NOTE_LIMIT: usize = 500;

/// How much of the reported text is kept with the report.
const EXCERPT_LIMIT: i32 = 1000;

/// A report as the website and the app send it.
#[laravel::input]
#[validate(authenticated)]
pub struct ReportForm {
    #[validate(required, one_of("post", "comment", "user", "message"))]
    pub target_type: String,
    #[validate(required, min_value(1), invalid = "That isn't something you can report.")]
    pub target_id: i64,
    #[validate(
        required,
        one_of(
            "spoiler",
            "spam",
            "harassment",
            "hate",
            "sexual",
            "child_safety",
            "violence",
            "self_harm",
            "impersonation",
            "privacy",
            "copyright",
            "other"
        )
    )]
    pub reason: String,
    #[validate(max_length(500))]
    pub note: Option<String>,
}

/// What filing a report did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filed {
    New,
    /// This fan already has an open report about the same thing.
    Already,
}

impl Filed {
    /// What the reporter is told, the same on the web and in the app.
    pub fn message(self) -> &'static str {
        match self {
            Filed::New => "Thanks for telling us. We'll look at it and let you know what we decide.",
            Filed::Already => "You've already reported this. We'll let you know what we decide.",
        }
    }
}

/// Files a report, if `reporter` can see the thing and it isn't theirs.
pub async fn file(reporter: &User, form: &ReportForm) -> laravel::Result<Filed> {
    let note = form
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty())
        .map(str::to_owned);
    if form.reason == "other" && note.is_none() {
        invalid!(note => "Tell us what's wrong, so we know what to look for.");
    }

    let (target_user_id, excerpt) = target(reporter, &form.target_type, form.target_id).await?;
    let (reporter_id, kind, id, reason) = (
        reporter.id,
        form.target_type.as_str(),
        form.target_id,
        form.reason.as_str(),
    );
    let inserted = db::query!(
        "INSERT INTO reports (reporter_id, target_type, target_id, target_user_id, reason, note, excerpt) \
         VALUES ({reporter_id}, {kind}, {id}, {target_user_id}, {reason}, {note}, {excerpt}) \
         ON CONFLICT (reporter_id, target_type, target_id) WHERE status = 'open' DO NOTHING"
    )
    .insert()
    .await?;

    // track B: a notification to staff about an urgent report goes here (track A builds them).
    Ok(match inserted.rows_affected() {
        1 => Filed::New,
        _ => Filed::Already,
    })
}

/// Whose the target is and its text as the reporter sees it, or 404 when the reporter can't see
/// it: missing, removed, behind a block either way, or its author banned.
async fn target(reporter: &User, kind: &str, id: i64) -> laravel::Result<(i64, Option<String>)> {
    let limit = EXCERPT_LIMIT;
    #[derive(db::FromRow)]
    struct Row {
        user_id: i64,
        excerpt: Option<String>,
    }

    let (own, row) = match kind {
        "post" => {
            let Some(post) = posts::find(id, Reader::Fan(Some(reporter.id)), true).await? else {
                return Err(laravel::abort(404));
            };
            if post.removed.is_some() {
                return Err(laravel::abort(404));
            }
            let row =
                db::query!("SELECT user_id, NULLIF(left(body, {limit}), '') AS excerpt FROM posts WHERE id = {id}")
                    .select_one_as::<Row>()
                    .await?;
            (post.is_own, row)
        }
        "comment" => {
            let Some(comment) = comments::find(id, Reader::Fan(Some(reporter.id))).await? else {
                return Err(laravel::abort(404));
            };
            let row = db::query!("SELECT user_id, left(body, {limit}) AS excerpt FROM comments WHERE id = {id}")
                .select_one_as::<Row>()
                .await?;
            (comment.is_own, row)
        }
        "user" => {
            let Some(user) = User::find(id).await? else {
                return Err(laravel::abort(404));
            };
            // Someone who blocked the reporter is a 404 to them, here as on the profile. Someone the
            // reporter blocked can still be reported: blocking and reporting go together.
            if user.standing() == Standing::Banned || blocks::relation(reporter.id, user.id).await?.blocked_by {
                return Err(laravel::abort(404));
            }
            let excerpt = match &user.bio {
                Some(bio) => format!("{} (@{})\n{}", user.name, user.handle, bio),
                None => format!("{} (@{})", user.name, user.handle),
            };
            let excerpt: String = excerpt.chars().take(EXCERPT_LIMIT as usize).collect();
            (
                user.id == reporter.id,
                Some(Row {
                    user_id: user.id,
                    excerpt: Some(excerpt),
                }),
            )
        }
        // No excerpt: a message is end-to-end private, so its text isn't copied into plain-text
        // reports. Staff read it on The Desk, one at a time and audited, while the report is open.
        "message" => {
            let reporter_id = reporter.id;
            let author = db::query!(
                "SELECT user_id, NULL::text AS excerpt FROM messages \
                 WHERE id = {id} AND kind = 'text' AND user_id IS NOT NULL"
            )
            .select_one_as::<Row>()
            .await?;
            let own = author.as_ref().is_some_and(|row| row.user_id == reporter_id);
            if !own && !conversation_desk::reportable(id, reporter_id).await? {
                return Err(laravel::abort(404));
            }
            (own, author)
        }
        _ => return Err(laravel::abort(404)),
    };

    if own {
        invalid!(target_id => "You can't report your own things. You can delete them instead.");
    }
    match row {
        Some(row) => Ok((row.user_id, row.excerpt)),
        None => Err(laravel::abort(404)),
    }
}

/// One of the signed-in fan's own reports, for Settings → Safety and the app. It says what was
/// reported and what came of it, never who decided.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct MyReport {
    pub id: i64,
    pub target_type: String,
    pub reason: String,
    /// Who the report was about, so the list reads "a post by @ren".
    pub about: Option<String>,
    pub status: String,
    /// UTC, ISO 8601.
    pub filed: String,
    /// Once decided: "removed", "action" (a warning, suspension or ban, not said which) or
    /// "no_action". Never who decided.
    pub outcome: Option<String>,
    /// UTC, ISO 8601, once decided.
    pub decided: Option<String>,
}

/// How many of their own reports a fan sees at a time.
pub const MINE_PAGE: i64 = 30;

/// A page of a fan's own reports, newest first, and where the next page starts.
#[derive(Clone, Debug, Serialize)]
pub struct MyReports {
    pub reports: Vec<MyReport>,
    pub next: Option<i64>,
}

pub async fn mine(reporter: i64, before: Option<i64>) -> laravel::Result<MyReports> {
    let (before, limit) = (before.unwrap_or(i64::MAX), MINE_PAGE + 1);
    let mut reports = db::query!(
        "SELECT r.id, r.target_type, r.reason, u.handle AS about, r.status, \
                to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS filed, \
                CASE WHEN d.id IS NULL THEN NULL WHEN d.outcome = 'dismissed' THEN 'no_action' \
                     WHEN d.outcome = 'removed' THEN 'removed' ELSE 'action' END AS outcome, \
                to_char(r.closed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS decided \
         FROM reports r LEFT JOIN users u ON u.id = r.target_user_id LEFT JOIN decisions d ON d.id = r.decision_id \
         WHERE r.reporter_id = {reporter} AND r.id < {before} ORDER BY r.id DESC LIMIT {limit}"
    )
    .select_as::<MyReport>()
    .await?;
    let next = match reports.len() as i64 > MINE_PAGE {
        true => {
            reports.truncate(MINE_PAGE as usize);
            reports.last().map(|report| report.id)
        }
        false => None,
    };

    Ok(MyReports { reports, next })
}

/// One thing in the Proof desk's queue: every open report about it, grouped.
#[derive(Clone, Debug, Serialize)]
pub struct Queued {
    pub target_type: String,
    pub target_id: i64,
    pub target_user_id: i64,
    pub handle: String,
    pub name: String,
    pub reports: i64,
    /// Distinct reasons, most reported first.
    pub reasons: Vec<String>,
    pub urgent: bool,
    /// The most recent excerpt: what the latest reporter saw.
    pub excerpt: Option<String>,
    /// Where staff can see it in place, while it still exists.
    pub link: Option<String>,
    /// Deleted by its author since it was reported: only the excerpt is left.
    pub gone: bool,
    /// UTC, ISO 8601; the page shows it in the reader's time zone.
    pub first_reported: String,
    /// Whether the viewer outranks the fan it's about, and so may decide it.
    pub decidable: bool,
    /// Held by Koma's rules: hidden until it's decided.
    pub held: bool,
}

/// How many things the queue shows at once.
pub const QUEUE_LIMIT: i64 = 100;

/// Open reports grouped by what they're about: urgent reasons first, then whatever the rules
/// hold (its author is waiting, and nobody else can read it), then the most reported, then the
/// longest waiting. Grouping and that order rule out a keyset cursor, so the queue is
/// capped instead and the page says how many more wait; working through it brings them up.
pub async fn queue(viewer: &User) -> laravel::Result<Vec<Queued>> {
    #[derive(db::FromRow)]
    struct Row {
        target_type: String,
        target_id: i64,
        target_user_id: i64,
        handle: String,
        name: String,
        reports: i64,
        reasons: String,
        urgent: bool,
        excerpt: Option<String>,
        comment_post_id: Option<i64>,
        message_conversation_id: Option<i64>,
        gone: bool,
        first_reported: String,
        held: bool,
    }
    let (limit, urgent) = (QUEUE_LIMIT, URGENT.join(","));
    let rows = db::query!(
        "SELECT g.target_type, g.target_id, g.target_user_id, g.handle, g.name, g.reports, g.urgent, \
                g.excerpt, g.first_reported, g.held, \
                CASE g.target_type WHEN 'comment' THEN (SELECT c.post_id FROM comments c WHERE c.id = g.target_id) END \
                    AS comment_post_id, \
                CASE g.target_type WHEN 'message' THEN (SELECT m.conversation_id FROM messages m WHERE m.id = g.target_id) END \
                    AS message_conversation_id, \
                CASE g.target_type \
                    WHEN 'post' THEN NOT EXISTS (SELECT 1 FROM posts p WHERE p.id = g.target_id) \
                    WHEN 'comment' THEN NOT EXISTS (SELECT 1 FROM comments c WHERE c.id = g.target_id) \
                    WHEN 'message' THEN NOT EXISTS (SELECT 1 FROM messages m WHERE m.id = g.target_id) \
                    ELSE false END AS gone, \
                (SELECT string_agg(reason, ',' ORDER BY n DESC, reason) FROM \
                    (SELECT x.reason, count(*) AS n FROM reports x \
                     WHERE x.status = 'open' AND x.target_type = g.target_type AND x.target_id = g.target_id \
                     GROUP BY x.reason) counted) AS reasons \
         FROM ( \
             SELECT r.target_type, r.target_id, r.target_user_id, u.handle, u.name, count(*) AS reports, \
                    bool_or(r.reason = ANY(string_to_array({urgent}, ','))) AS urgent, bool_or(r.held) AS held, \
                    (array_agg(r.excerpt ORDER BY r.id DESC))[1] AS excerpt, \
                    to_char(min(r.created_at) AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS first_reported, \
                    min(r.id) AS first_id \
             FROM reports r JOIN users u ON u.id = r.target_user_id \
             WHERE r.status = 'open' \
             GROUP BY r.target_type, r.target_id, r.target_user_id, u.handle, u.name \
             ORDER BY urgent DESC, held DESC, reports DESC, first_id \
             LIMIT {limit}) g \
         ORDER BY g.urgent DESC, g.held DESC, g.reports DESC, g.first_id"
    )
    .select_as::<Row>()
    .await?;
    let ranks = decisions::staff_ranks().await?;
    let rank = |id: i64| ranks.get(&id).copied().unwrap_or(0);

    Ok(rows
        .into_iter()
        .map(|row| {
            let link = match (row.target_type.as_str(), row.gone) {
                (_, true) => None,
                ("post", _) => Some(format!("/p/{}", row.target_id)),
                ("comment", _) => row.comment_post_id.map(|post| format!("/p/{post}#comments")),
                ("message", _) => row
                    .message_conversation_id
                    .map(|conversation| format!("/desk/conversations/{conversation}")),
                _ => Some(format!("/@{}", row.handle)),
            };
            Queued {
                target_type: row.target_type,
                target_id: row.target_id,
                target_user_id: row.target_user_id,
                handle: row.handle,
                name: row.name,
                reports: row.reports,
                reasons: row.reasons.split(',').map(str::to_owned).collect(),
                urgent: row.urgent,
                excerpt: row.excerpt,
                link,
                gone: row.gone,
                first_reported: row.first_reported,
                decidable: row.target_user_id != viewer.id && rank(viewer.id) > rank(row.target_user_id),
                held: row.held,
            }
        })
        .collect())
}

/// How many things wait in the queue, for The Desk's overview and navigation.
pub async fn open_count() -> laravel::Result<i64> {
    Ok(db::query!(
        "SELECT count(*) FROM (SELECT 1 FROM reports WHERE status = 'open' GROUP BY target_type, target_id) waiting"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0))
}

/// How many open reports name one fan, for their page in The Desk.
pub async fn open_against(user_id: i64) -> laravel::Result<i64> {
    Ok(
        db::query!("SELECT count(*) FROM reports WHERE target_user_id = {user_id} AND status = 'open'")
            .scalar::<i64>()
            .await?
            .unwrap_or(0),
    )
}
