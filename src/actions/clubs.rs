//! Clubs: fans gathered around a show or a shared love.
//!
//! Who may see what is decided here and nowhere else:
//!
//! - A **public** club shows everything to everyone: its notices, members and posts.
//! - A **private** club shows its name and description to everyone, so it can be found, but its
//!   posts, notices and members only to members. Joining is by request, which a moderator or the
//!   owner approves. Its posts' pictures are kept on the private disk, so even a copied picture
//!   address shows nothing to anyone else.
//! - A **suspended** club shows nothing to fans at all, members included, until staff lift it.
//!
//! Posts in a club are read through `posts::hydrate` like every other post, which applies the
//! same rule, so the post page, the app, comments and anything added later (search) can't leak a
//! private club's posts by forgetting to check.
//!
//! Roles: the **owner** (exactly one, guaranteed by a unique index) runs the club, names
//! moderators and can hand the club to another member. **Moderators** approve requests, post
//! notices and remove members. **Members** read and post.

use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::actions::notifications::{self, News};
use crate::actions::{audit, post_pictures, posts};
use crate::http::resources::PersonSummary;
use crate::models::{Club, Series, User};

/// A fan can run this many clubs at once: enough for anyone, too few to squat on every name.
pub const MAX_OWNED: i64 = 10;
/// Notices kept on the board; posting another drops the oldest unpinned one.
pub const MAX_NOTICES: i64 = 20;
const PAGE: i64 = 24;
const MEMBERS_PAGE: i64 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Member,
    Moderator,
    Owner,
}

impl Role {
    pub fn parse(value: &str) -> Option<Role> {
        match value {
            "member" => Some(Role::Member),
            "moderator" => Some(Role::Moderator),
            "owner" => Some(Role::Owner),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Member => "member",
            Role::Moderator => "moderator",
            Role::Owner => "owner",
        }
    }
}

/// Where the signed-in fan stands with a club.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Standing {
    pub role: Option<Role>,
    /// Waiting for a moderator to approve their request to join.
    pub requested: bool,
}

impl Standing {
    pub fn is_member(&self) -> bool {
        self.role.is_some()
    }

    pub fn moderates(&self) -> bool {
        self.role >= Some(Role::Moderator)
    }

    pub fn owns(&self) -> bool {
        self.role == Some(Role::Owner)
    }
}

pub async fn standing(club_id: i64, user_id: Option<i64>) -> laravel::Result<Standing> {
    let Some(user_id) = user_id else {
        return Ok(Standing::default());
    };
    #[derive(db::FromRow)]
    struct Row {
        role: Option<String>,
        requested: bool,
    }
    let row = db::query!(
        "SELECT (SELECT role FROM club_members WHERE club_id = {club_id} AND user_id = {user_id}) AS role, \
                EXISTS (SELECT 1 FROM club_requests WHERE club_id = {club_id} AND user_id = {user_id}) AS requested"
    )
    .select_one_as::<Row>()
    .await?;

    Ok(row
        .map(|row| Standing {
            role: row.role.as_deref().and_then(Role::parse),
            requested: row.requested,
        })
        .unwrap_or_default())
}

/// Whether a fan may see anything of this club at all. A suspended club is gone for fans.
pub fn is_visible(club: &Club) -> bool {
    !club.is_suspended()
}

/// Whether a fan may read inside: its posts, notices and members.
pub fn can_read(club: &Club, standing: &Standing) -> bool {
    is_visible(club) && (!club.is_private() || standing.is_member())
}

/// A club in a list.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct ClubCard {
    #[serde(skip)]
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub private: bool,
    pub members_count: i32,
    pub series_title: Option<String>,
    pub series_slug: Option<String>,
}

/// One club as its page and the app show it.
#[derive(Clone, Debug, Serialize)]
pub struct ClubDetail {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub private: bool,
    pub members_count: i32,
    pub series: Option<ClubSeries>,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ClubSeries {
    pub slug: String,
    pub title: String,
    pub theme_colour: Option<String>,
}

pub async fn detail(club: &Club) -> laravel::Result<ClubDetail> {
    let series = match club.series_id {
        Some(id) => Series::find(id).await?.map(|series| ClubSeries {
            slug: series.slug,
            title: series.title,
            theme_colour: series.theme_colour,
        }),
        None => None,
    };

    Ok(ClubDetail {
        slug: club.slug.clone(),
        name: club.name.clone(),
        description: club.description.clone(),
        private: club.is_private(),
        members_count: club.members_count,
        series,
        created_at: iso(club.created_at),
    })
}

/// Browse: the biggest clubs first, optionally by name. Private clubs are listed (their name
/// and description are public) so fans can ask to join; suspended ones aren't.
pub async fn browse(q: Option<&str>, before: Option<&str>) -> laravel::Result<(Vec<ClubCard>, Option<String>)> {
    let (count, id) = parse_cursor(before);
    let limit = PAGE + 1;
    let mut cards =
        match q.map(str::trim).filter(|q| !q.is_empty()) {
            Some(q) => {
                let pattern = crate::actions::browse::title_pattern(q);
                db::query!(
                "SELECT c.id, c.slug, c.name, c.description, (c.visibility = 'private') AS private, c.members_count, \
                        s.title AS series_title, s.slug AS series_slug \
                 FROM clubs c LEFT JOIN series s ON s.id = c.series_id \
                 WHERE c.suspended_at IS NULL AND lower(c.name) LIKE {pattern} \
                   AND (c.members_count, -c.id) < ({count}, {id}) \
                 ORDER BY c.members_count DESC, c.id LIMIT {limit}"
            )
            .select_as::<ClubCard>()
            .await?
            }
            None => db::query!(
                "SELECT c.id, c.slug, c.name, c.description, (c.visibility = 'private') AS private, c.members_count, \
                        s.title AS series_title, s.slug AS series_slug \
                 FROM clubs c LEFT JOIN series s ON s.id = c.series_id \
                 WHERE c.suspended_at IS NULL AND (c.members_count, -c.id) < ({count}, {id}) \
                 ORDER BY c.members_count DESC, c.id LIMIT {limit}"
            )
            .select_as::<ClubCard>()
            .await?,
        };

    let next = (cards.len() as i64 > PAGE).then(|| {
        let last = &cards[PAGE as usize - 1];
        format!("{}:{}", last.members_count, last.id)
    });
    cards.truncate(PAGE as usize);

    Ok((cards, next))
}

/// The clubs a fan belongs to, the most recently joined first.
pub async fn mine(user_id: i64) -> laravel::Result<Vec<ClubCard>> {
    db::query!(
        "SELECT c.id, c.slug, c.name, c.description, (c.visibility = 'private') AS private, c.members_count, \
                s.title AS series_title, s.slug AS series_slug \
         FROM club_members m JOIN clubs c ON c.id = m.club_id LEFT JOIN series s ON s.id = c.series_id \
         WHERE m.user_id = {user_id} AND c.suspended_at IS NULL \
         ORDER BY m.created_at DESC LIMIT 50"
    )
    .select_as::<ClubCard>()
    .await
}

/// The clubs about one series, for its page.
pub async fn about_series(series_id: i64) -> laravel::Result<Vec<ClubCard>> {
    db::query!(
        "SELECT c.id, c.slug, c.name, c.description, (c.visibility = 'private') AS private, c.members_count, \
                s.title AS series_title, s.slug AS series_slug \
         FROM clubs c JOIN series s ON s.id = c.series_id \
         WHERE c.series_id = {series_id} AND c.suspended_at IS NULL \
         ORDER BY c.members_count DESC LIMIT 6"
    )
    .select_as::<ClubCard>()
    .await
}

/// A club's name, description and settings, as the start and manage forms send them.
#[laravel::input]
#[validate(authenticated)]
pub struct ClubForm {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    #[validate(required, one_of("public", "private"))]
    pub visibility: String,
    #[validate(max_length(120))]
    pub series: Option<String>,
}

/// What a valid form becomes.
pub struct Settings {
    name: String,
    description: String,
    visibility: String,
    series_id: Option<i64>,
}

/// Cleans and checks the form: a visible name of 3 to 60 characters, a description up to 500,
/// and a series that is in the catalogue.
pub async fn settings(form: ClubForm) -> laravel::Result<Settings> {
    let name = one_line(&form.name);
    let length = name.chars().count();
    if !(3..=60).contains(&length) {
        invalid!(name => "Give the club a name of 3 to 60 characters.");
    }
    let description = posts::clean(form.description.as_deref().unwrap_or_default());
    if description.chars().count() > 500 {
        invalid!(description => "Keep the description to 500 characters.");
    }
    let series_id = match form.series.as_deref().map(str::trim).filter(|slug| !slug.is_empty()) {
        Some(slug) => match Series::query().filter(Series::slug.eq(slug)).first().await? {
            Some(series) => Some(series.id),
            None => invalid!(series => "That series isn't in the catalogue."),
        },
        None => None,
    };

    Ok(Settings {
        name,
        description,
        visibility: form.visibility,
        series_id,
    })
}

/// Starts a club with `owner` as its owner and only member. The slug comes from the name, with
/// a number added when it's taken; a name with no Latin letters gets a short random one.
pub async fn start(owner: &User, settings: Settings) -> laravel::Result<Club> {
    let owner_id = owner.id;
    let owned = db::query!("SELECT count(*) FROM club_members WHERE user_id = {owner_id} AND role = 'owner'")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if owned >= MAX_OWNED {
        invalid!(name => format!("You already run {MAX_OWNED} clubs. Hand one over before starting another."));
    }

    let base = slug_base(&settings.name, "club");
    let Settings {
        name,
        description,
        visibility,
        series_id,
    } = settings;
    let (name, description, visibility) = (name.as_str(), description.as_str(), visibility.as_str());

    for attempt in 0..12 {
        let slug = match attempt {
            0 => base.clone(),
            1..=9 => format!("{base}-{}", attempt + 1),
            _ => format!("{base}-{}", laravel::str::random(5).to_lowercase()),
        };
        if RESERVED.contains(&slug.as_str()) {
            continue;
        }
        let slug = slug.as_str();
        let created = db::transaction(async |_| {
            let id = db::query!(
                "INSERT INTO clubs (slug, name, description, visibility, series_id, members_count, created_at, updated_at) \
                 VALUES ({slug}, {name}, {description}, {visibility}, {series_id}, 1, now(), now()) \
                 ON CONFLICT (slug) DO NOTHING RETURNING id"
            )
            .scalar::<i64>()
            .await?;
            if let Some(id) = id {
                db::query!("INSERT INTO club_members (club_id, user_id, role) VALUES ({id}, {owner_id}, 'owner')")
                    .statement()
                    .await?;
            }
            Ok(id)
        })
        .await?;

        if let Some(id) = created {
            return Club::find(id).await?.ok_or_else(|| laravel::abort(500));
        }
    }

    invalid!(name => "That name is taken many times over. Try another.")
}

/// Saves new settings. When the club turns private its posts' pictures leave the public disk.
/// A private club stays private: its members wrote for each other, so turning it public would
/// publish everything they said there (owner decision, default applied).
pub async fn update(club: &Club, settings: Settings) -> laravel::Result<()> {
    let id = club.id;
    if club.visibility == "private" && settings.visibility != "private" {
        invalid!(visibility => "A private club stays private, so what members wrote for each other stays between them.");
    }
    let (name, description, visibility, series_id) = (
        settings.name.as_str(),
        settings.description.as_str(),
        settings.visibility.as_str(),
        settings.series_id,
    );
    db::query!(
        "UPDATE clubs SET name = {name}, description = {description}, visibility = {visibility}, \
                series_id = {series_id}, updated_at = now() WHERE id = {id}"
    )
    .update()
    .await?;

    // Every save of a private club moves its pictures again, so a move that failed part-way
    // last time is finished now.
    if settings.visibility == "private" || settings.visibility != club.visibility {
        refresh_pictures(id).await?;
    }

    Ok(())
}

/// What joining did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joined {
    Member,
    Requested,
    Already,
}

/// Joins a public club, or asks to join a private one.
pub async fn join(club: &Club, fan: &User, message: &str) -> laravel::Result<Joined> {
    let (club_id, user_id) = (club.id, fan.id);
    if banned(club_id, user_id).await? {
        invalid!(membership => format!("A moderator removed you from this club. You can come back {BAN_DAYS} days after."));
    }
    if club.is_private() {
        if standing(club_id, Some(user_id)).await?.is_member() {
            return Ok(Joined::Already);
        }
        let message: String = one_line(message).chars().take(300).collect();
        let asked = db::transaction(async |_| {
            let asked = db::query!(
                "INSERT INTO club_requests (club_id, user_id, message) VALUES ({club_id}, {user_id}, {message}) \
                 ON CONFLICT DO NOTHING"
            )
            .update()
            .await?;
            // Track A: the owner and moderators hear there's someone at the door, one line per club
            // while unread. Who asked is on the requests list, for them only.
            if asked == 1 {
                let team = db::query!(
                    "SELECT user_id FROM club_members WHERE club_id = {club_id} AND role IN ('owner', 'moderator')"
                )
                .select_as::<i64>()
                .await?;
                notifications::tell(&team, News::ClubRequest { club_id }).await?;
            }
            Ok(asked)
        })
        .await?;
        return Ok(match asked {
            1 => Joined::Requested,
            _ => Joined::Already,
        });
    }

    db::transaction(async |_| add_member(club_id, user_id).await)
        .await
        .map(|added| match added {
            true => Joined::Member,
            false => Joined::Already,
        })
}

/// Leaves a club, or withdraws a request to join. The owner can't leave without handing the
/// club to someone first, so a club is never left without one.
pub async fn leave(club: &Club, fan: &User) -> laravel::Result<()> {
    let (club_id, user_id) = (club.id, fan.id);
    if standing(club_id, Some(user_id)).await?.owns() {
        invalid!(membership => "Hand the club to another member before you leave it.");
    }
    db::query!("DELETE FROM club_requests WHERE club_id = {club_id} AND user_id = {user_id}")
        .delete()
        .await?;
    db::transaction(async |_| remove_member(club_id, user_id).await).await?;

    Ok(())
}

/// A moderator letting someone in. False when there was no such request.
pub async fn approve(club: &Club, user_id: i64) -> laravel::Result<bool> {
    let club_id = club.id;
    db::transaction(async |_| {
        let asked = db::query!(
            "DELETE FROM club_requests WHERE club_id = {club_id} AND user_id = {user_id} \
             AND EXISTS (SELECT 1 FROM users WHERE id = {user_id} AND banned_at IS NULL)"
        )
        .delete()
        .await?;
        if asked == 0 {
            return Ok(false);
        }
        add_member(club_id, user_id).await?;
        // Track A: the fan hears they're in.
        notifications::tell(&[user_id], News::ClubJoined { club_id }).await?;
        Ok(true)
    })
    .await
}

pub async fn decline(club: &Club, user_id: i64) -> laravel::Result<bool> {
    let club_id = club.id;
    Ok(
        db::query!("DELETE FROM club_requests WHERE club_id = {club_id} AND user_id = {user_id}")
            .delete()
            .await?
            == 1,
    )
}

/// Makes a member a moderator or a moderator a member. Only the owner may, and never on
/// themselves (handing over the club is `transfer`).
pub async fn set_role(club: &Club, by: &Standing, user_id: i64, role: Role) -> laravel::Result<bool> {
    if !by.owns() || role == Role::Owner {
        return Err(laravel::abort(403));
    }
    let (club_id, role) = (club.id, role.as_str());
    Ok(db::query!(
        "UPDATE club_members SET role = {role} WHERE club_id = {club_id} AND user_id = {user_id} AND role <> 'owner'"
    )
    .update()
    .await?
        == 1)
}

/// Removes a member. Moderators may remove members; the owner may remove anyone but themselves.
pub async fn expel(club: &Club, by: &Standing, by_id: i64, user_id: i64) -> laravel::Result<bool> {
    let club_id = club.id;
    let Some(target) = standing(club_id, Some(user_id)).await?.role else {
        return Ok(false);
    };
    let allowed = match (by.role, target) {
        (_, Role::Owner) => false,
        (Some(Role::Owner), _) => true,
        (Some(Role::Moderator), Role::Member) => true,
        _ => false,
    };
    if !allowed {
        return Err(laravel::abort(403));
    }

    // A removal comes with a ban, so the fan can't walk straight back in (see `BAN_DAYS`).
    let now = laravel::now().timestamp();
    db::transaction(async |_| {
        let removed = remove_member(club_id, user_id).await?;
        if removed {
            db::query!(
                "INSERT INTO club_bans (club_id, user_id, banned_by, created_at) \
                 VALUES ({club_id}, {user_id}, {by_id}, {now}) \
                 ON CONFLICT (club_id, user_id) DO UPDATE SET banned_by = EXCLUDED.banned_by, created_at = EXCLUDED.created_at"
            )
            .statement()
            .await?;
        }
        Ok(removed)
    })
    .await
}

/// How long a fan a moderator removed stays out: no joining and no asking to.
pub const BAN_DAYS: i64 = 30;

/// Whether a moderator removed the fan from the club in the last `BAN_DAYS` days.
async fn banned(club_id: i64, user_id: i64) -> laravel::Result<bool> {
    let since = laravel::now().timestamp() - laravel::time::SignedDuration::from_hours(24 * BAN_DAYS);
    Ok(db::query!(
        "SELECT EXISTS (SELECT 1 FROM club_bans WHERE club_id = {club_id} AND user_id = {user_id} AND created_at > {since})"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}

/// Hands the club to another member. The old owner stays on as a moderator. `staff` is set
/// when The Desk does it, and is written to the audit log in the same transaction.
pub async fn transfer(club: &Club, to_user_id: i64, staff: Option<(&User, &str, &Request)>) -> laravel::Result<bool> {
    let club_id = club.id;
    db::transaction(async |_| {
        let target = db::query!(
            "SELECT role FROM club_members m JOIN users u ON u.id = m.user_id \
             WHERE m.club_id = {club_id} AND m.user_id = {to_user_id} AND u.banned_at IS NULL FOR UPDATE OF m"
        )
        .scalar::<String>()
        .await?;
        match target.as_deref() {
            None => return Ok(false),
            Some("owner") => return Ok(true),
            Some(_) => {}
        }
        let owned = db::query!("SELECT count(*) FROM club_members WHERE user_id = {to_user_id} AND role = 'owner'")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        if owned >= MAX_OWNED {
            invalid!(user => format!("They already run {MAX_OWNED} clubs, so they can't take on another."));
        }
        let previous = db::query!(
            "UPDATE club_members SET role = 'moderator' WHERE club_id = {club_id} AND role = 'owner' RETURNING user_id"
        )
        .scalar::<i64>()
        .await?;
        db::query!("UPDATE club_members SET role = 'owner' WHERE club_id = {club_id} AND user_id = {to_user_id}")
            .update()
            .await?;
        if let Some((staff, reason, request)) = staff {
            audit::record(
                staff,
                "club.owner_transferred",
                ("club", club_id),
                json!({ "from_user_id": previous, "to_user_id": to_user_id, "reason": reason }),
                Some(request),
            )
            .await?;
        }
        Ok(true)
    })
    .await
}

/// Staff suspending a club: it disappears for fans, members included, and its posts' pictures
/// leave the public disk. Audited in the same transaction. False when it was already suspended.
pub async fn suspend(staff: &User, club: &Club, reason: &str, request: &Request) -> laravel::Result<bool> {
    let (club_id, staff_id) = (club.id, staff.id);
    let changed = db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE clubs SET suspended_at = now(), suspended_by = {staff_id}, suspension_reason = {reason}, \
                    updated_at = now() WHERE id = {club_id} AND suspended_at IS NULL"
        )
        .update()
        .await?;
        if changed == 1 {
            audit::record(
                staff,
                "club.suspended",
                ("club", club_id),
                json!({ "reason": reason }),
                Some(request),
            )
            .await?;
        }
        Ok(changed == 1)
    })
    .await?;
    // Even when already suspended: this finishes a suspension whose pictures didn't all move.
    refresh_pictures(club_id).await?;

    Ok(changed)
}

pub async fn unsuspend(staff: &User, club: &Club, request: &Request) -> laravel::Result<bool> {
    let club_id = club.id;
    let changed = db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE clubs SET suspended_at = NULL, suspended_by = NULL, suspension_reason = NULL, updated_at = now() \
             WHERE id = {club_id} AND suspended_at IS NOT NULL"
        )
        .update()
        .await?;
        if changed == 1 {
            audit::record(staff, "club.unsuspended", ("club", club_id), json!({}), Some(request)).await?;
        }
        Ok(changed == 1)
    })
    .await?;
    refresh_pictures(club_id).await?;

    Ok(changed)
}

/// Puts each of the club's post pictures where the club's settings say: public for a public,
/// unsuspended club, private otherwise. Safe to run again.
async fn refresh_pictures(club_id: i64) -> laravel::Result<()> {
    let ids = db::query!("SELECT id FROM posts WHERE club_id = {club_id} AND images_count > 0")
        .select_as::<i64>()
        .await?;
    if ids.is_empty() {
        return Ok(());
    }
    // Withhold all, then release those that may be public: release checks the club itself.
    post_pictures::withhold(&ids).await?;
    post_pictures::release(&ids).await
}

/// Someone in the club, with their role.
#[derive(Clone, Debug, Serialize)]
pub struct Member {
    pub person: PersonSummary,
    pub role: Role,
    pub joined_at: String,
}

/// The owner and moderators, then a page of everyone, the most recently joined first. Who the
/// reader may see is the handler's to apply, as on followers (track B).
pub async fn members(club_id: i64, before: Option<&str>) -> laravel::Result<(Vec<Member>, Option<String>)> {
    let (at, id) = parse_time_cursor(before);
    let limit = MEMBERS_PAGE + 1;
    #[derive(db::FromRow)]
    struct Row {
        user_id: i64,
        role: String,
        joined: f64,
    }
    let mut rows = db::query!(
        "SELECT m.user_id, m.role, extract(epoch FROM m.created_at)::float8 AS joined \
         FROM club_members m JOIN users u ON u.id = m.user_id AND u.banned_at IS NULL \
         WHERE m.club_id = {club_id} AND (m.created_at, m.user_id) < (to_timestamp({at}) AT TIME ZONE 'UTC', {id}) \
         ORDER BY m.created_at DESC, m.user_id DESC LIMIT {limit}"
    )
    .select_as::<Row>()
    .await?;
    let next = (rows.len() as i64 > MEMBERS_PAGE).then(|| {
        let last = &rows[MEMBERS_PAGE as usize - 1];
        format!("{}:{}", last.joined, last.user_id)
    });
    rows.truncate(MEMBERS_PAGE as usize);

    let ids: Vec<i64> = rows.iter().map(|row| row.user_id).collect();
    let people = User::query().filter(User::id.is_in(ids)).get().await?;
    let members = rows
        .iter()
        .filter_map(|row| {
            let person = people.iter().find(|person| person.id == row.user_id)?;
            Some(Member {
                person: PersonSummary::from(person),
                role: Role::parse(&row.role)?,
                joined_at: iso(Timestamp::from_second(row.joined as i64).ok()?),
            })
        })
        .collect();

    Ok((members, next))
}

/// The owner and moderators, owner first.
pub async fn team(club_id: i64) -> laravel::Result<Vec<Member>> {
    #[derive(db::FromRow)]
    struct Row {
        user_id: i64,
        role: String,
        created_at: Timestamp,
    }
    let rows = db::query!(
        "SELECT m.user_id, m.role, m.created_at FROM club_members m JOIN users u ON u.id = m.user_id \
         WHERE m.club_id = {club_id} AND m.role IN ('owner', 'moderator') AND u.banned_at IS NULL \
         ORDER BY (m.role = 'owner') DESC, m.created_at LIMIT 30"
    )
    .select_as::<Row>()
    .await?;
    let ids: Vec<i64> = rows.iter().map(|row| row.user_id).collect();
    let people = User::query().filter(User::id.is_in(ids)).get().await?;

    Ok(rows
        .iter()
        .filter_map(|row| {
            let person = people.iter().find(|person| person.id == row.user_id)?;
            Some(Member {
                person: PersonSummary::from(person),
                role: Role::parse(&row.role)?,
                joined_at: iso(row.created_at),
            })
        })
        .collect())
}

/// Someone waiting to join.
#[derive(Clone, Debug, Serialize)]
pub struct JoinRequest {
    pub person: PersonSummary,
    pub message: String,
    pub asked_at: String,
}

/// Pending requests, oldest first, for the moderators.
pub async fn requests(club_id: i64) -> laravel::Result<Vec<JoinRequest>> {
    #[derive(db::FromRow)]
    struct Row {
        user_id: i64,
        message: String,
        created_at: Timestamp,
    }
    let rows = db::query!(
        "SELECT r.user_id, r.message, r.created_at FROM club_requests r JOIN users u ON u.id = r.user_id \
         WHERE r.club_id = {club_id} AND u.banned_at IS NULL ORDER BY r.created_at LIMIT 100"
    )
    .select_as::<Row>()
    .await?;
    let ids: Vec<i64> = rows.iter().map(|row| row.user_id).collect();
    let people = User::query().filter(User::id.is_in(ids)).get().await?;

    Ok(rows
        .iter()
        .filter_map(|row| {
            let person = people.iter().find(|person| person.id == row.user_id)?;
            Some(JoinRequest {
                person: PersonSummary::from(person),
                message: row.message.clone(),
                asked_at: iso(row.created_at),
            })
        })
        .collect())
}

pub async fn requests_count(club_id: i64) -> laravel::Result<i64> {
    Ok(
        db::query!("SELECT count(*) FROM club_requests WHERE club_id = {club_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0),
    )
}

/// A notice on the club's board.
#[derive(Clone, Debug, Serialize)]
pub struct Notice {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub pinned: bool,
    pub author: Option<PersonSummary>,
    pub posted_at: String,
}

pub async fn notices(club_id: i64) -> laravel::Result<Vec<Notice>> {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        user_id: Option<i64>,
        title: String,
        body: String,
        pinned: bool,
        created_at: Timestamp,
    }
    let limit = MAX_NOTICES;
    let rows = db::query!(
        "SELECT id, user_id, title, body, pinned, created_at FROM club_notices WHERE club_id = {club_id} \
         ORDER BY pinned DESC, id DESC LIMIT {limit}"
    )
    .select_as::<Row>()
    .await?;
    let ids: Vec<i64> = rows.iter().filter_map(|row| row.user_id).collect();
    let people = User::query().filter(User::id.is_in(ids)).get().await?;

    Ok(rows
        .into_iter()
        .map(|row| Notice {
            id: row.id,
            author: row
                .user_id
                .and_then(|id| {
                    people
                        .iter()
                        .find(|person| person.id == id && person.banned_at.is_none())
                })
                .map(PersonSummary::from),
            title: row.title,
            body: row.body,
            pinned: row.pinned,
            posted_at: iso(row.created_at),
        })
        .collect())
}

#[laravel::input]
#[validate(authenticated)]
pub struct NoticeForm {
    #[validate(required, max_length(240))]
    pub title: String,
    #[validate(required, max_length(2000))]
    pub body: String,
    #[serde(default)]
    pub pinned: bool,
}

/// Puts a notice on the board, dropping the oldest unpinned one past the limit.
pub async fn post_notice(club: &Club, author: &User, form: NoticeForm) -> laravel::Result<i64> {
    let title = one_line(&form.title);
    let body = posts::clean(&form.body);
    if title.is_empty() || title.chars().count() > 120 {
        invalid!(title => "Give the notice a title of up to 120 characters.");
    }
    if body.is_empty() || body.chars().count() > 1000 {
        invalid!(body => "Write the notice in up to 1,000 characters.");
    }
    let (club_id, user_id, pinned, keep) = (club.id, author.id, form.pinned, MAX_NOTICES);
    let (title, body) = (title.as_str(), body.as_str());

    db::transaction(async |_| {
        let id = db::query!(
            "INSERT INTO club_notices (club_id, user_id, title, body, pinned) \
             VALUES ({club_id}, {user_id}, {title}, {body}, {pinned}) RETURNING id"
        )
        .scalar::<i64>()
        .await?
        .ok_or_else(|| laravel::abort(500))?;
        db::query!(
            "DELETE FROM club_notices WHERE club_id = {club_id} AND NOT pinned AND id NOT IN ( \
                 SELECT id FROM club_notices WHERE club_id = {club_id} ORDER BY pinned DESC, id DESC LIMIT {keep})"
        )
        .delete()
        .await?;
        Ok(id)
    })
    .await
}

pub async fn delete_notice(club: &Club, notice_id: i64) -> laravel::Result<bool> {
    let club_id = club.id;
    Ok(
        db::query!("DELETE FROM club_notices WHERE id = {notice_id} AND club_id = {club_id}")
            .delete()
            .await?
            == 1,
    )
}

/// The club a post is being written in: the fan must be a member and the club not suspended.
pub async fn for_posting(author: &User, slug: Option<&str>) -> laravel::Result<Option<posts::InClub>> {
    let Some(slug) = slug.map(str::trim).filter(|slug| !slug.is_empty()) else {
        return Ok(None);
    };
    let club = Club::query().filter(Club::slug.eq(slug)).first().await?;
    let Some(club) = club.filter(is_visible) else {
        invalid!(club => "That club isn't open for posts.");
    };
    if !standing(club.id, Some(author.id)).await?.is_member() {
        invalid!(club => "Join the club to post in it.");
    }

    Ok(Some(posts::InClub {
        id: club.id,
        private: club.is_private(),
        slug: club.slug,
        name: club.name,
    }))
}

/// A row in The Desk's list of clubs.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct DeskRow {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub private: bool,
    pub members_count: i32,
    pub suspended: bool,
    pub owner_handle: Option<String>,
    pub created_at: Timestamp,
}

/// The Desk's list, newest first, by name or slug, and optionally only suspended clubs.
pub async fn for_desk(
    q: Option<&str>,
    suspended: bool,
    before: Option<i64>,
) -> laravel::Result<(Vec<DeskRow>, Option<i64>)> {
    let (before, limit) = (before.unwrap_or(i64::MAX), PAGE + 1);
    let pattern = q
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(crate::actions::browse::title_pattern)
        .unwrap_or_else(|| "%".to_owned());
    let mut rows = db::query!(
        "SELECT c.id, c.slug, c.name, (c.visibility = 'private') AS private, c.members_count, \
                (c.suspended_at IS NOT NULL) AS suspended, u.handle AS owner_handle, c.created_at \
         FROM clubs c \
         LEFT JOIN club_members o ON o.club_id = c.id AND o.role = 'owner' \
         LEFT JOIN users u ON u.id = o.user_id \
         WHERE c.id < {before} AND (lower(c.name) LIKE {pattern} OR c.slug LIKE {pattern}) \
           AND (NOT {suspended} OR c.suspended_at IS NOT NULL) \
         ORDER BY c.id DESC LIMIT {limit}"
    )
    .select_as::<DeskRow>()
    .await?;
    let next = (rows.len() as i64 > PAGE).then(|| rows[PAGE as usize - 1].id);
    rows.truncate(PAGE as usize);

    Ok((rows, next))
}

/// Adds a member and counts them, inside the caller's transaction. False when already in.
async fn add_member(club_id: i64, user_id: i64) -> laravel::Result<bool> {
    let added = db::query!(
        "INSERT INTO club_members (club_id, user_id, role) VALUES ({club_id}, {user_id}, 'member') ON CONFLICT DO NOTHING"
    )
    .update()
    .await?;
    if added == 1 {
        db::query!("UPDATE clubs SET members_count = members_count + 1 WHERE id = {club_id}")
            .update()
            .await?;
    }
    Ok(added == 1)
}

/// Removes a member who isn't the owner and counts them out, inside the caller's transaction.
async fn remove_member(club_id: i64, user_id: i64) -> laravel::Result<bool> {
    let removed =
        db::query!("DELETE FROM club_members WHERE club_id = {club_id} AND user_id = {user_id} AND role <> 'owner'")
            .delete()
            .await?;
    if removed == 1 {
        db::query!("UPDATE clubs SET members_count = greatest(members_count - 1, 0) WHERE id = {club_id}")
            .update()
            .await?;
        // A private club's events are for members, so a fan who leaves or is removed gives up
        // their answers to the ones still ahead: they couldn't take them back from outside, and
        // a "going" would keep holding a place. The counts come down with them.
        let now = laravel::now().timestamp();
        db::query!(
            "WITH gone AS ( \
                 DELETE FROM event_rsvps r USING events e, clubs c \
                 WHERE r.event_id = e.id AND e.club_id = c.id AND c.id = {club_id} AND c.visibility = 'private' \
                   AND r.user_id = {user_id} AND e.ends_at > {now} \
                 RETURNING r.event_id, r.status) \
             UPDATE events e SET \
                 going_count = greatest(going_count - (SELECT count(*) FROM gone g WHERE g.event_id = e.id AND g.status = 'going')::int, 0), \
                 interested_count = greatest(interested_count - (SELECT count(*) FROM gone g WHERE g.event_id = e.id AND g.status = 'interested')::int, 0) \
             WHERE e.id IN (SELECT event_id FROM gone)"
        )
        .update()
        .await?;
    }
    Ok(removed == 1)
}

/// Slugs a club can't have, because a route of their own already uses the address.
pub(crate) const RESERVED: [&str; 2] = ["new", "mine"];

/// An address from a name: ASCII, lowercase and hyphenated, at most 50 characters. A name with
/// no Latin letters gets `{fallback}-` and six random characters instead.
pub(crate) fn slug_base(name: &str, fallback: &str) -> String {
    let slug: String = name.ascii().slug().chars().take(50).collect();
    let slug = slug.trim_matches('-').to_owned();
    match slug.len() >= 3
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        true => slug,
        false => format!("{fallback}-{}", laravel::str::random(6).to_lowercase()),
    }
}

/// One line of visible text: what `posts::clean` keeps, with every run of whitespace a space.
pub fn one_line(text: &str) -> String {
    posts::clean(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Browse pages by member count, then id, so `(members_count, -id)` falls strictly from page to page.
fn parse_cursor(cursor: Option<&str>) -> (i32, i64) {
    cursor
        .and_then(|cursor| cursor.split_once(':'))
        .and_then(|(count, id)| Some((count.parse().ok()?, -id.parse::<i64>().ok()?)))
        .unwrap_or((i32::MAX, i64::MAX))
}

pub(crate) fn parse_time_cursor(cursor: Option<&str>) -> (f64, i64) {
    cursor
        .and_then(|cursor| cursor.split_once(':'))
        .and_then(|(at, id)| Some((at.parse().ok()?, id.parse().ok()?)))
        .unwrap_or((1e11, i64::MAX))
}

pub(crate) fn iso(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}
