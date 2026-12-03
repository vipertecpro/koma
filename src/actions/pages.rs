//! Pages: a studio, a creator or a fan group speaking as itself.
//!
//! - Anyone can read a page and its posts, and any fan can follow it. A **suspended** page is
//!   gone for fans until staff lift it, its managers included.
//! - **Managers** post as the page. The **owner** (exactly one, kept so by a unique index) also
//!   edits it, adds and removes managers, hands it over and asks for verification. Who manages a
//!   page is shown only to its managers and staff: a creator's personal account stays theirs.
//! - **Verification** is a request with evidence that staff approve or decline in The Desk. A
//!   verified page shows a badge on the page and on its posts. Renaming a verified page drops the
//!   badge, so a verified name can't be traded for someone else's.
//!
//! A page's posts are read through `posts::hydrate` like every other post, which hides a
//! suspended page's posts on every path.

use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::actions::clubs::{RESERVED, iso, one_line, slug_base};
use crate::actions::notifications::{self, News};
use crate::actions::{audit, post_pictures, posts};
use crate::http::resources::PersonSummary;
use crate::models::{Page, User};

/// A fan can own this many pages: a creator, a group and a spare, not a squatter's portfolio.
pub const MAX_OWNED: i64 = 5;
/// People who may post as one page, owner included.
pub const MAX_MANAGERS: i64 = 10;
const PAGE_SIZE: i64 = 24;
pub const KINDS: [&str; 3] = ["studio", "creator", "fan_group"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Manager,
    Owner,
}

impl Role {
    fn parse(role: &str) -> Option<Role> {
        match role {
            "owner" => Some(Role::Owner),
            "manager" => Some(Role::Manager),
            _ => None,
        }
    }
}

/// Where the signed-in fan stands with a page.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Standing {
    pub role: Option<Role>,
    pub following: bool,
}

impl Standing {
    pub fn manages(&self) -> bool {
        self.role.is_some()
    }

    pub fn owns(&self) -> bool {
        self.role == Some(Role::Owner)
    }
}

pub async fn standing(page_id: i64, user_id: Option<i64>) -> laravel::Result<Standing> {
    let Some(user_id) = user_id else {
        return Ok(Standing::default());
    };
    #[derive(db::FromRow)]
    struct Row {
        role: Option<String>,
        following: bool,
    }
    let row = db::query!(
        "SELECT (SELECT role FROM page_managers WHERE page_id = {page_id} AND user_id = {user_id}) AS role, \
                EXISTS (SELECT 1 FROM page_follows WHERE page_id = {page_id} AND user_id = {user_id}) AS following"
    )
    .select_one_as::<Row>()
    .await?;

    Ok(row
        .map(|row| Standing {
            role: row.role.as_deref().and_then(Role::parse),
            following: row.following,
        })
        .unwrap_or_default())
}

/// A page in a list.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct PageCard {
    #[serde(skip)]
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub kind: String,
    pub about: String,
    pub followers_count: i32,
    pub verified: bool,
}

/// One page as its own page and the app show it.
#[derive(Clone, Debug, Serialize)]
pub struct PageDetail {
    pub slug: String,
    pub name: String,
    pub kind: String,
    pub about: String,
    pub website: Option<String>,
    pub followers_count: i32,
    pub verified: bool,
    pub created_at: String,
}

pub fn detail(page: &Page) -> PageDetail {
    PageDetail {
        slug: page.slug.clone(),
        name: page.name.clone(),
        kind: page.kind.clone(),
        about: page.about.clone(),
        website: page.website.clone(),
        followers_count: page.followers_count,
        verified: page.is_verified(),
        created_at: iso(page.created_at),
    }
}

/// Browse: the most-followed pages first, of one kind or all, optionally by name.
pub async fn browse(
    kind: Option<&str>,
    q: Option<&str>,
    before: Option<&str>,
) -> laravel::Result<(Vec<PageCard>, Option<String>)> {
    let (count, id) = parse_cursor(before);
    let limit = PAGE_SIZE + 1;
    // One comma-separated parameter, so both shapes of the query share a cached plan.
    let kinds: String = match kind.filter(|kind| KINDS.contains(kind)) {
        Some(kind) => kind.to_owned(),
        None => KINDS.join(","),
    };
    let mut cards = match q.map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => {
            let pattern = crate::actions::browse::title_pattern(q);
            db::query!(
                "SELECT id, slug, name, kind, about, followers_count, (verified_at IS NOT NULL) AS verified \
                 FROM pages WHERE suspended_at IS NULL AND kind = ANY(string_to_array({kinds}, ',')) AND lower(name) LIKE {pattern} \
                   AND (followers_count, id) < ({count}, {id}) \
                 ORDER BY followers_count DESC, id DESC LIMIT {limit}"
            )
            .select_as::<PageCard>()
            .await?
        }
        None => {
            db::query!(
                "SELECT id, slug, name, kind, about, followers_count, (verified_at IS NOT NULL) AS verified \
                 FROM pages WHERE suspended_at IS NULL AND kind = ANY(string_to_array({kinds}, ',')) \
                   AND (followers_count, id) < ({count}, {id}) \
                 ORDER BY followers_count DESC, id DESC LIMIT {limit}"
            )
            .select_as::<PageCard>()
            .await?
        }
    };
    let next = (cards.len() as i64 > PAGE_SIZE).then(|| {
        let last = &cards[PAGE_SIZE as usize - 1];
        format!("{}:{}", last.followers_count, last.id)
    });
    cards.truncate(PAGE_SIZE as usize);

    Ok((cards, next))
}

/// The pages a fan manages, owned ones first. Suspended ones are included so their managers
/// can see why they're gone.
pub async fn managed_by(user_id: i64) -> laravel::Result<Vec<PageCard>> {
    db::query!(
        "SELECT p.id, p.slug, p.name, p.kind, p.about, p.followers_count, (p.verified_at IS NOT NULL) AS verified \
         FROM page_managers m JOIN pages p ON p.id = m.page_id \
         WHERE m.user_id = {user_id} AND p.suspended_at IS NULL \
         ORDER BY (m.role = 'owner') DESC, p.name LIMIT 50"
    )
    .select_as::<PageCard>()
    .await
}

/// A page's details as the start and manage forms send them.
#[laravel::input]
#[validate(authenticated)]
pub struct PageForm {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, one_of("studio", "creator", "fan_group"))]
    pub kind: String,
    #[validate(max_length(2000))]
    pub about: Option<String>,
    #[validate(max_length(200))]
    pub website: Option<String>,
}

/// What a valid form becomes.
pub struct Settings {
    name: String,
    kind: String,
    about: String,
    website: Option<String>,
}

/// Cleans and checks the form: a name of 2 to 60 visible characters, an about of up to 1,000,
/// and a website that is an https address.
pub fn settings(form: PageForm) -> laravel::Result<Settings> {
    let name = one_line(&form.name);
    if !(2..=60).contains(&name.chars().count()) {
        invalid!(name => "Give the page a name of 2 to 60 characters.");
    }
    let about = posts::clean(form.about.as_deref().unwrap_or_default());
    if about.chars().count() > 1000 {
        invalid!(about => "Keep the about to 1,000 characters.");
    }
    let website = match form.website.as_deref().map(str::trim).filter(|url| !url.is_empty()) {
        Some(url) => Some(website(url)?),
        None => None,
    };

    Ok(Settings {
        name,
        kind: form.kind,
        about,
        website,
    })
}

/// An https address with a host that has a dot in it and nothing that could break out of a link.
fn website(url: &str) -> laravel::Result<String> {
    let Some(rest) = url.strip_prefix("https://") else {
        invalid!(website => "The website needs to start with https://");
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let bad = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\\' | '`');
    if host.is_empty() || !host.contains('.') || host.contains('@') || url.len() > 200 || url.chars().any(bad) {
        invalid!(website => "That doesn't look like a web address.");
    }

    Ok(url.to_owned())
}

/// Starts a page with `owner` as its owner and only manager.
pub async fn start(owner: &User, settings: Settings) -> laravel::Result<Page> {
    let owner_id = owner.id;
    let owned = db::query!("SELECT count(*) FROM page_managers WHERE user_id = {owner_id} AND role = 'owner'")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if owned >= MAX_OWNED {
        invalid!(name => format!("You already own {MAX_OWNED} pages. Hand one over before starting another."));
    }

    let base = slug_base(&settings.name, "page");
    let Settings {
        name,
        kind,
        about,
        website,
    } = settings;
    let (name, kind, about) = (name.as_str(), kind.as_str(), about.as_str());

    for attempt in 0..12 {
        let slug = match attempt {
            0 => base.clone(),
            1..=9 => format!("{base}-{}", attempt + 1),
            _ => format!("{base}-{}", laravel::str::random(5).to_lowercase()),
        };
        if RESERVED.contains(&slug.as_str()) {
            continue;
        }
        let (slug, website) = (slug.as_str(), website.clone());
        let created = db::transaction(async |_| {
            let id = db::query!(
                "INSERT INTO pages (slug, name, kind, about, website, created_at, updated_at) \
                 VALUES ({slug}, {name}, {kind}, {about}, {website}, now(), now()) \
                 ON CONFLICT (slug) DO NOTHING RETURNING id"
            )
            .scalar::<i64>()
            .await?;
            if let Some(id) = id {
                db::query!("INSERT INTO page_managers (page_id, user_id, role) VALUES ({id}, {owner_id}, 'owner')")
                    .statement()
                    .await?;
            }
            Ok(id)
        })
        .await?;

        if let Some(id) = created {
            return Page::find(id).await?.ok_or_else(|| laravel::abort(500));
        }
    }

    invalid!(name => "That name is taken many times over. Try another.")
}

/// What saving a page's details did to its badge.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Saved {
    /// The page was verified and its name or kind changed, so the badge is off.
    pub unverified: bool,
    /// A request was waiting and the name or kind changed, so it was withdrawn: staff would
    /// otherwise approve a name they never checked.
    pub request_withdrawn: bool,
}

/// Saves the owner's changes. The row is locked first, so a badge staff give at the same moment
/// can't land on a name they never saw.
pub async fn update(page: &Page, settings: Settings) -> laravel::Result<Saved> {
    let page_id = page.id;
    let Settings {
        name,
        kind,
        about,
        website,
    } = settings;
    db::transaction(async |_| {
        let current =
            db::query!("SELECT name, kind, (verified_at IS NOT NULL) FROM pages WHERE id = {page_id} FOR UPDATE")
                .select_one_as::<(String, String, bool)>()
                .await?;
        let Some((old_name, old_kind, verified)) = current else {
            return Err(laravel::abort(404));
        };
        let changed = name != old_name || kind != old_kind;
        let unverified = verified && changed;
        db::query!(
            "UPDATE pages SET name = {name}, kind = {kind}, about = {about}, website = {website}, updated_at = now(), \
                    verified_at = CASE WHEN {unverified} THEN NULL ELSE verified_at END, \
                    verified_by = CASE WHEN {unverified} THEN NULL ELSE verified_by END \
             WHERE id = {page_id}"
        )
        .update()
        .await?;
        let withdrawn = match changed {
            true => {
                db::query!("DELETE FROM page_verifications WHERE page_id = {page_id} AND status = 'pending'")
                    .delete()
                    .await?
            }
            false => 0,
        };

        Ok(Saved {
            unverified,
            request_withdrawn: withdrawn > 0,
        })
    })
    .await
}

/// Follows a page, counted once however often it's tapped. False when already following.
pub async fn follow(page: &Page, fan: &User) -> laravel::Result<bool> {
    let (page_id, user_id) = (page.id, fan.id);
    db::transaction(async |_| {
        let added = db::query!(
            "INSERT INTO page_follows (page_id, user_id) VALUES ({page_id}, {user_id}) ON CONFLICT DO NOTHING"
        )
        .update()
        .await?;
        if added == 1 {
            db::query!("UPDATE pages SET followers_count = followers_count + 1 WHERE id = {page_id}")
                .update()
                .await?;
        }
        Ok(added == 1)
    })
    .await
}

pub async fn unfollow(page: &Page, fan: &User) -> laravel::Result<bool> {
    let (page_id, user_id) = (page.id, fan.id);
    db::transaction(async |_| {
        let removed = db::query!("DELETE FROM page_follows WHERE page_id = {page_id} AND user_id = {user_id}")
            .delete()
            .await?;
        if removed == 1 {
            db::query!("UPDATE pages SET followers_count = greatest(followers_count - 1, 0) WHERE id = {page_id}")
                .update()
                .await?;
        }
        Ok(removed == 1)
    })
    .await
}

/// Someone who may post as the page.
#[derive(Clone, Debug, Serialize)]
pub struct Manager {
    pub person: PersonSummary,
    pub role: Role,
    pub added_at: String,
}

/// The page's managers, owner first. Only for the managers themselves and staff.
pub async fn managers(page_id: i64) -> laravel::Result<Vec<Manager>> {
    #[derive(db::FromRow)]
    struct Row {
        user_id: i64,
        role: String,
        created_at: Timestamp,
    }
    let rows = db::query!(
        "SELECT m.user_id, m.role, m.created_at FROM page_managers m JOIN users u ON u.id = m.user_id \
         WHERE m.page_id = {page_id} AND u.banned_at IS NULL \
         ORDER BY (m.role = 'owner') DESC, m.created_at LIMIT 20"
    )
    .select_as::<Row>()
    .await?;
    let ids: Vec<i64> = rows.iter().map(|row| row.user_id).collect();
    let people = User::query().filter(User::id.is_in(ids)).get().await?;

    Ok(rows
        .iter()
        .filter_map(|row| {
            let person = people.iter().find(|person| person.id == row.user_id)?;
            Some(Manager {
                person: PersonSummary::from(person),
                role: Role::parse(&row.role)?,
                added_at: iso(row.created_at),
            })
        })
        .collect())
}

/// The owner adding a manager by handle. The person must exist and not be banned.
pub async fn add_manager(page: &Page, handle: &str) -> laravel::Result<User> {
    let handle = handle.trim().trim_start_matches('@').to_lowercase();
    let person = User::query().filter(User::handle.eq(handle.as_str())).first().await?;
    let Some(person) = person.filter(|person| person.banned_at.is_none()) else {
        invalid!(handle => "There's nobody on Koma with that handle.");
    };
    let (page_id, user_id) = (page.id, person.id);
    // One statement, so two adds at once can't both slip under the limit.
    let added = db::query!(
        "INSERT INTO page_managers (page_id, user_id, role) \
         SELECT {page_id}, {user_id}, 'manager' \
         WHERE (SELECT count(*) FROM page_managers WHERE page_id = {page_id}) < {MAX_MANAGERS} \
         ON CONFLICT DO NOTHING"
    )
    .update()
    .await?;
    if added == 0 && !standing(page_id, Some(user_id)).await?.manages() {
        invalid!(handle => format!("A page can have up to {MAX_MANAGERS} managers."));
    }
    // Track A: the new manager hears they can post as the page. Nobody else does: who manages a
    // page is for its managers.
    if added == 1 {
        notifications::tell(&[user_id], News::PageManager { page_id }).await?;
    }

    Ok(person)
}

/// Removes a manager. The owner may remove anyone but themselves; a manager may step down.
pub async fn remove_manager(page: &Page, by: &User, by_standing: &Standing, user_id: i64) -> laravel::Result<bool> {
    if !(by_standing.owns() || by.id == user_id) {
        return Err(laravel::abort(403));
    }
    let page_id = page.id;
    Ok(
        db::query!("DELETE FROM page_managers WHERE page_id = {page_id} AND user_id = {user_id} AND role <> 'owner'")
            .delete()
            .await?
            == 1,
    )
}

/// Hands the page to another manager. The old owner stays on as a manager. A verified page
/// loses its badge, and a pending request is withdrawn, so a verified name can't be traded
/// without staff seeing it again.
pub async fn transfer(page: &Page, to_user_id: i64) -> laravel::Result<bool> {
    let page_id = page.id;
    db::transaction(async |_| {
        let target = db::query!(
            "SELECT role FROM page_managers m JOIN users u ON u.id = m.user_id \
             WHERE m.page_id = {page_id} AND m.user_id = {to_user_id} AND u.banned_at IS NULL FOR UPDATE OF m"
        )
        .scalar::<String>()
        .await?;
        match target.as_deref() {
            None => return Ok(false),
            Some("owner") => return Ok(true),
            Some(_) => {}
        }
        let owned = db::query!("SELECT count(*) FROM page_managers WHERE user_id = {to_user_id} AND role = 'owner'")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        if owned >= MAX_OWNED {
            invalid!(user => format!("They already own {MAX_OWNED} pages, so they can't take on another."));
        }
        db::query!(
            "UPDATE pages SET verified_at = NULL, verified_by = NULL, updated_at = now() \
             WHERE id = {page_id} AND verified_at IS NOT NULL"
        )
        .update()
        .await?;
        db::query!("DELETE FROM page_verifications WHERE page_id = {page_id} AND status = 'pending'")
            .delete()
            .await?;
        db::query!("UPDATE page_managers SET role = 'manager' WHERE page_id = {page_id} AND role = 'owner'")
            .update()
            .await?;
        db::query!("UPDATE page_managers SET role = 'owner' WHERE page_id = {page_id} AND user_id = {to_user_id}")
            .update()
            .await?;
        Ok(true)
    })
    .await
}

/// A request to be verified, as the owner and staff see it.
#[derive(Clone, Debug, Serialize)]
pub struct Verification {
    pub id: i64,
    pub status: String,
    pub evidence: String,
    pub note: Option<String>,
    pub requested_by: Option<String>,
    pub requested_at: String,
    pub reviewed_at: Option<String>,
}

#[derive(db::FromRow)]
struct VerificationRow {
    id: i64,
    status: String,
    evidence: String,
    note: Option<String>,
    handle: Option<String>,
    created_at: Timestamp,
    reviewed_at: Option<Timestamp>,
}

impl From<VerificationRow> for Verification {
    fn from(row: VerificationRow) -> Self {
        Verification {
            id: row.id,
            status: row.status,
            evidence: row.evidence,
            note: row.note,
            requested_by: row.handle,
            requested_at: iso(row.created_at),
            reviewed_at: row.reviewed_at.map(iso),
        }
    }
}

/// The page's requests, newest first.
pub async fn verifications(page_id: i64) -> laravel::Result<Vec<Verification>> {
    Ok(db::query!(
        "SELECT v.id, v.status, v.evidence, v.note, u.handle, v.created_at, v.reviewed_at \
         FROM page_verifications v LEFT JOIN users u ON u.id = v.requested_by \
         WHERE v.page_id = {page_id} ORDER BY v.id DESC LIMIT 10"
    )
    .select_as::<VerificationRow>()
    .await?
    .into_iter()
    .map(Verification::from)
    .collect())
}

#[laravel::input]
#[validate(authenticated)]
pub struct VerificationForm {
    /// Where staff can check the page is who it says: an official site or account that links
    /// back, and anything else that helps.
    #[validate(required, max_length(2000))]
    pub evidence: String,
}

/// The owner asking staff to verify the page. One request may wait at a time.
pub async fn request_verification(page: &Page, owner: &User, form: VerificationForm) -> laravel::Result<()> {
    if page.is_verified() {
        invalid!(evidence => "This page is already verified.");
    }
    let evidence = posts::clean(&form.evidence);
    if evidence.is_empty() || evidence.chars().count() > 1000 {
        invalid!(evidence => "Tell staff how to check, in up to 1,000 characters.");
    }
    let (page_id, owner_id) = (page.id, owner.id);
    let asked = db::query!(
        "INSERT INTO page_verifications (page_id, requested_by, evidence) VALUES ({page_id}, {owner_id}, {evidence}) \
         ON CONFLICT (page_id) WHERE status = 'pending' DO NOTHING"
    )
    .update()
    .await?;
    if asked == 0 {
        invalid!(evidence => "A request is already waiting for review.");
    }

    Ok(())
}

/// Staff approving or declining a request. Audited in the same transaction. False when the
/// request wasn't waiting (someone else got there first).
pub async fn review(staff: &User, page: &Page, approve: bool, note: &str, request: &Request) -> laravel::Result<bool> {
    let (page_id, staff_id) = (page.id, staff.id);
    let status = if approve { "approved" } else { "declined" };
    let note = Some(note.trim()).filter(|note| !note.is_empty());
    db::transaction(async |_| {
        let reviewed = db::query!(
            "UPDATE page_verifications SET status = {status}, reviewed_by = {staff_id}, reviewed_at = now(), \
                    note = {note} \
             WHERE page_id = {page_id} AND status = 'pending' RETURNING id"
        )
        .scalar::<i64>()
        .await?;
        let Some(verification_id) = reviewed else {
            return Ok(false);
        };
        if approve {
            db::query!(
                "UPDATE pages SET verified_at = now(), verified_by = {staff_id}, updated_at = now() WHERE id = {page_id}"
            )
            .update()
            .await?;
        }
        audit::record(
            staff,
            if approve { "page.verified" } else { "page.verification_declined" },
            ("page", page_id),
            json!({ "verification_id": verification_id, "note": note }),
            Some(request),
        )
        .await?;
        // Track A: the owner hears the answer. No actor: which staff member answered stays on The Desk.
        let owner = db::query!("SELECT user_id FROM page_managers WHERE page_id = {page_id} AND role = 'owner'")
            .select_as::<i64>()
            .await?;
        notifications::tell(&owner, News::PageVerification { page_id, approved: approve }).await?;
        Ok(true)
    })
    .await
}

/// Staff taking a page's badge away.
pub async fn unverify(staff: &User, page: &Page, reason: &str, request: &Request) -> laravel::Result<bool> {
    let page_id = page.id;
    db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE pages SET verified_at = NULL, verified_by = NULL, updated_at = now() \
             WHERE id = {page_id} AND verified_at IS NOT NULL"
        )
        .update()
        .await?;
        if changed == 1 {
            audit::record(
                staff,
                "page.unverified",
                ("page", page_id),
                json!({ "reason": reason }),
                Some(request),
            )
            .await?;
        }
        Ok(changed == 1)
    })
    .await
}

/// Staff suspending a page: it and its posts disappear for fans, managers included, and its
/// posts' pictures leave the public disk. Audited in the same transaction.
pub async fn suspend(staff: &User, page: &Page, reason: &str, request: &Request) -> laravel::Result<bool> {
    let (page_id, staff_id) = (page.id, staff.id);
    let changed = db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE pages SET suspended_at = now(), suspended_by = {staff_id}, suspension_reason = {reason}, \
                    updated_at = now() WHERE id = {page_id} AND suspended_at IS NULL"
        )
        .update()
        .await?;
        if changed == 1 {
            audit::record(
                staff,
                "page.suspended",
                ("page", page_id),
                json!({ "reason": reason }),
                Some(request),
            )
            .await?;
        }
        Ok(changed == 1)
    })
    .await?;
    refresh_pictures(page_id).await?;

    Ok(changed)
}

pub async fn unsuspend(staff: &User, page: &Page, request: &Request) -> laravel::Result<bool> {
    let page_id = page.id;
    let changed = db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE pages SET suspended_at = NULL, suspended_by = NULL, suspension_reason = NULL, updated_at = now() \
             WHERE id = {page_id} AND suspended_at IS NOT NULL"
        )
        .update()
        .await?;
        if changed == 1 {
            audit::record(staff, "page.unsuspended", ("page", page_id), json!({}), Some(request)).await?;
        }
        Ok(changed == 1)
    })
    .await?;
    refresh_pictures(page_id).await?;

    Ok(changed)
}

/// Puts each of the page's post pictures where the page's standing says. Safe to run again.
async fn refresh_pictures(page_id: i64) -> laravel::Result<()> {
    let ids = db::query!("SELECT id FROM posts WHERE page_id = {page_id} AND images_count > 0")
        .select_as::<i64>()
        .await?;
    if ids.is_empty() {
        return Ok(());
    }
    post_pictures::withhold(&ids).await?;
    post_pictures::release(&ids).await
}

/// The page a post is being written as: the author must manage it and it must not be suspended.
pub async fn for_posting(author: &User, slug: Option<&str>) -> laravel::Result<Option<posts::AsPage>> {
    let Some(slug) = slug.map(str::trim).filter(|slug| !slug.is_empty()) else {
        return Ok(None);
    };
    let page = Page::query().filter(Page::slug.eq(slug)).first().await?;
    let Some(page) = page.filter(|page| !page.is_suspended()) else {
        invalid!(page => "That page isn't open for posts.");
    };
    if !standing(page.id, Some(author.id)).await?.manages() {
        invalid!(page => "Only the page's managers can post as it.");
    }

    Ok(Some(posts::AsPage {
        id: page.id,
        slug: page.slug,
        name: page.name,
    }))
}

/// A row in The Desk's list of pages.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct DeskRow {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub kind: String,
    pub followers_count: i32,
    pub verified: bool,
    pub suspended: bool,
    pub waiting: bool,
    pub owner_handle: Option<String>,
    pub created_at: Timestamp,
}

/// The Desk's list, newest first: everything, pages waiting for verification, verified pages or
/// suspended pages, by name or slug.
pub async fn for_desk(
    q: Option<&str>,
    state: &str,
    before: Option<i64>,
) -> laravel::Result<(Vec<DeskRow>, Option<i64>)> {
    let (before, limit) = (before.unwrap_or(i64::MAX), PAGE_SIZE + 1);
    let pattern = crate::actions::browse::title_pattern(q.unwrap_or_default().trim());
    let state = state.to_owned();
    let mut rows = db::query!(
        "SELECT p.id, p.slug, p.name, p.kind, p.followers_count, (p.verified_at IS NOT NULL) AS verified, \
                (p.suspended_at IS NOT NULL) AS suspended, \
                EXISTS (SELECT 1 FROM page_verifications v WHERE v.page_id = p.id AND v.status = 'pending') AS waiting, \
                (SELECT u.handle FROM page_managers m JOIN users u ON u.id = m.user_id \
                 WHERE m.page_id = p.id AND m.role = 'owner') AS owner_handle, p.created_at \
         FROM pages p \
         WHERE p.id < {before} AND (lower(p.name) LIKE {pattern} OR p.slug LIKE {pattern}) \
           AND CASE {state} \
                 WHEN 'waiting' THEN EXISTS (SELECT 1 FROM page_verifications v WHERE v.page_id = p.id AND v.status = 'pending') \
                 WHEN 'verified' THEN p.verified_at IS NOT NULL \
                 WHEN 'suspended' THEN p.suspended_at IS NOT NULL \
                 ELSE true END \
         ORDER BY p.id DESC LIMIT {limit}"
    )
    .select_as::<DeskRow>()
    .await?;
    let next = (rows.len() as i64 > PAGE_SIZE).then(|| rows[PAGE_SIZE as usize - 1].id);
    rows.truncate(PAGE_SIZE as usize);

    Ok((rows, next))
}

/// Pages by follower count, then id, both falling from page to page.
fn parse_cursor(cursor: Option<&str>) -> (i32, i64) {
    cursor
        .and_then(|cursor| cursor.split_once(':'))
        .and_then(|(count, id)| Some((count.parse().ok()?, id.parse().ok()?)))
        .unwrap_or((i32::MAX, i64::MAX))
}
