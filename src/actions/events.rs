//! Events: screenings, meetups and cosplay gatherings, online or in person.
//!
//! Who may see what is decided here and nowhere else:
//!
//! - An event is hosted by a **fan**, a **club** or a **page**. A club's event follows the club:
//!   a private club's events are for its members, and a suspended club's are gone. A page's event
//!   is gone while the page is suspended. Fans see the club or the page as the host, never which
//!   moderator or manager made it.
//! - A **suspended** event is gone for everyone but staff. A **cancelled** event stays readable,
//!   marked as cancelled, but takes no answers and drops out of lists and reminders.
//! - An in-person event's **city** is public. Its venue and address, and an online event's link,
//!   are hidden from everyone but people going and the host team when the host asks for that.
//!   They're left out of the response, not hidden in the page.
//!
//! Times are stored in UTC, with the host's IANA time zone beside them. The website shows each
//! time in the reader's own zone, and in JST and IST when the reader's zone is unknown. Every
//! comparison binds the app's clock as a UTC value instead of SQL `now()`: the columns have no
//! zone, and Postgres reads them in the server's own zone when they meet `now()`.
//!
//! The host team: the fan who made a fan's event, a club's owner and moderators, or a page's
//! managers. They edit and cancel the event and see who's going.

use laravel::db;
use laravel::prelude::*;
use laravel::time::{SignedDuration, Timestamp, civil};
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::actions::blocks::{self, Visibility};
use crate::actions::clubs::{self, iso, one_line};
use crate::actions::notifications::{self, News};
use crate::actions::posts::{self, Reader};
use crate::actions::{audit, pages};
use crate::events::signals::Signal;
use crate::http::resources::PersonSummary;
use crate::models::{Club, Event, Page, User};

pub const PAGE_SIZE: i64 = 24;
pub const KINDS: [&str; 4] = ["screening", "meetup", "cosplay", "other"];
/// How many upcoming events one fan may host at once, their clubs' and pages' included.
pub const MAX_UPCOMING: i64 = 20;
/// How many people going the event page lists.
pub const GOING_SHOWN: i64 = 50;
/// How far ahead an event may be planned.
const MAX_AHEAD: SignedDuration = SignedDuration::from_hours(2 * 366 * 24);
const MAX_LENGTH: SignedDuration = SignedDuration::from_hours(7 * 24);
const LOCAL: &str = "%Y-%m-%dT%H:%M";

/// Who hosts an event, as fans see it.
#[derive(Clone, Debug, Serialize)]
pub struct Host {
    /// `fan`, `club` or `page`.
    pub kind: &'static str,
    pub name: String,
    /// The fan's handle, or the club's or page's slug.
    pub slug: String,
    pub verified: bool,
}

/// An event in a list.
#[derive(Clone, Debug, Serialize)]
pub struct EventCard {
    pub id: i64,
    pub title: String,
    pub kind: String,
    pub online: bool,
    pub starts_at: String,
    pub ends_at: String,
    pub time_zone: String,
    pub city: Option<String>,
    pub host: Host,
    pub going_count: i32,
    pub interested_count: i32,
    pub capacity: Option<i32>,
    pub full: bool,
    pub cancelled: bool,
    pub ended: bool,
    /// The reader's answer: `going`, `interested` or none.
    pub rsvp: Option<String>,
}

/// An event's page. The venue, address and link are `None` when they're kept for people going
/// and this reader isn't one; `place_hidden` says so.
#[derive(Clone, Debug, Serialize)]
pub struct EventDetail {
    #[serde(flatten)]
    pub card: EventCard,
    pub description: String,
    pub venue: Option<String>,
    pub address: Option<String>,
    pub link: Option<String>,
    pub where_for_going: bool,
    pub place_hidden: bool,
    /// The start and end as the host's wall clock, for the edit form: `2026-12-20T21:00`.
    pub starts_local: String,
    pub ends_local: String,
    pub remind: Option<bool>,
    pub can_manage: bool,
    /// Whether this reader may see the list of people going.
    pub can_see_going: bool,
}

#[derive(db::FromRow)]
struct Row {
    id: i64,
    user_id: i64,
    title: String,
    description: String,
    kind: String,
    online: bool,
    starts_at: Timestamp,
    ends_at: Timestamp,
    time_zone: String,
    city: Option<String>,
    venue: Option<String>,
    address: Option<String>,
    link: Option<String>,
    where_for_going: bool,
    capacity: Option<i32>,
    going_count: i32,
    interested_count: i32,
    cancelled: bool,
    suspended: bool,
    author_name: String,
    author_handle: String,
    author_verified: bool,
    author_banned: bool,
    club_slug: Option<String>,
    club_name: Option<String>,
    club_private: Option<bool>,
    club_suspended: Option<bool>,
    club_role: Option<String>,
    page_slug: Option<String>,
    page_name: Option<String>,
    page_verified: Option<bool>,
    page_suspended: Option<bool>,
    page_role: Option<String>,
    rsvp: Option<String>,
    remind: Option<bool>,
}

impl Row {
    /// The rule at the top of this file, for one reader.
    fn visible(&self, staff: bool) -> bool {
        staff
            || (!self.suspended
                && !self.author_banned
                && (self.club_slug.is_none()
                    || (!self.club_suspended.unwrap_or(false)
                        && (!self.club_private.unwrap_or(false) || self.club_role.is_some())))
                && (self.page_slug.is_none() || !self.page_suspended.unwrap_or(false)))
    }

    fn manages(&self, viewer: Option<i64>) -> bool {
        if self.club_slug.is_some() {
            return matches!(self.club_role.as_deref(), Some("owner" | "moderator"));
        }
        if self.page_slug.is_some() {
            return self.page_role.is_some();
        }
        viewer == Some(self.user_id)
    }

    fn host(&self) -> Host {
        match (&self.club_slug, &self.page_slug) {
            (Some(slug), _) => Host {
                kind: "club",
                name: self.club_name.clone().unwrap_or_default(),
                slug: slug.clone(),
                verified: false,
            },
            (None, Some(slug)) => Host {
                kind: "page",
                name: self.page_name.clone().unwrap_or_default(),
                slug: slug.clone(),
                verified: self.page_verified.unwrap_or(false),
            },
            (None, None) => Host {
                kind: "fan",
                name: self.author_name.clone(),
                slug: self.author_handle.clone(),
                verified: self.author_verified,
            },
        }
    }

    fn card(&self, now: Timestamp) -> EventCard {
        EventCard {
            id: self.id,
            title: self.title.clone(),
            kind: self.kind.clone(),
            online: self.online,
            starts_at: iso(self.starts_at),
            ends_at: iso(self.ends_at),
            time_zone: self.time_zone.clone(),
            city: self.city.clone(),
            host: self.host(),
            going_count: self.going_count,
            interested_count: self.interested_count,
            capacity: self.capacity,
            full: self.capacity.is_some_and(|capacity| self.going_count >= capacity),
            cancelled: self.cancelled,
            ended: self.ends_at <= now,
            rsvp: self.rsvp.clone(),
        }
    }
}

/// Loads events by id, in the order given, leaving out any this reader may not see. Every event
/// Koma shows comes through here.
async fn hydrate(ids: &[i64], reader: Reader) -> laravel::Result<Vec<(Row, bool)>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let (viewer, staff) = match reader {
        Reader::Fan(viewer) => (viewer, false),
        Reader::Staff => (None, true),
    };
    let viewer_id = viewer.unwrap_or(0);
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let rows = db::query!(
        "SELECT e.id, e.user_id, e.title, e.description, e.kind, e.online, e.starts_at, e.ends_at, e.time_zone, \
                e.city, e.venue, e.address, e.link, e.where_for_going, e.capacity, e.going_count, e.interested_count, \
                (e.cancelled_at IS NOT NULL) AS cancelled, (e.suspended_at IS NOT NULL) AS suspended, \
                u.name AS author_name, u.handle AS author_handle, (u.verified_at IS NOT NULL) AS author_verified, \
                (u.banned_at IS NOT NULL) AS author_banned, \
                c.slug AS club_slug, c.name AS club_name, (c.visibility = 'private') AS club_private, \
                (c.suspended_at IS NOT NULL) AS club_suspended, cm.role AS club_role, \
                pg.slug AS page_slug, pg.name AS page_name, (pg.verified_at IS NOT NULL) AS page_verified, \
                (pg.suspended_at IS NOT NULL) AS page_suspended, pm.role AS page_role, \
                r.status AS rsvp, r.remind \
         FROM events e \
         JOIN users u ON u.id = e.user_id \
         LEFT JOIN clubs c ON c.id = e.club_id \
         LEFT JOIN club_members cm ON cm.club_id = e.club_id AND cm.user_id = {viewer_id} \
         LEFT JOIN pages pg ON pg.id = e.page_id \
         LEFT JOIN page_managers pm ON pm.page_id = e.page_id AND pm.user_id = {viewer_id} \
         LEFT JOIN event_rsvps r ON r.event_id = e.id AND r.user_id = {viewer_id} \
         WHERE e.id = ANY(string_to_array({list}, ',')::bigint[])"
    )
    .select_as::<Row>()
    .await?;

    let mut found: Vec<(Row, bool)> = rows
        .into_iter()
        .filter(|row| row.visible(staff))
        .map(|row| {
            let manages = row.manages(viewer);
            (row, manages)
        })
        .collect();
    found.sort_by_key(|(row, _)| ids.iter().position(|id| *id == row.id));

    Ok(found)
}

/// One event's page, if this reader may see it.
pub async fn find(id: i64, reader: Reader) -> laravel::Result<Option<EventDetail>> {
    let staff = matches!(reader, Reader::Staff);
    let now = laravel::now().timestamp();
    let Some((row, manages)) = hydrate(&[id], reader).await?.into_iter().next() else {
        return Ok(None);
    };
    let going = row.rsvp.as_deref() == Some("going");
    let insider = going || manages || staff;
    let place_hidden = row.where_for_going && !insider;
    let local = |at: Timestamp| {
        at.in_tz(&row.time_zone)
            .map(|zoned| zoned.strftime(LOCAL).to_string())
            .unwrap_or_else(|_| at.strftime(LOCAL).to_string())
    };

    Ok(Some(EventDetail {
        card: row.card(now),
        description: row.description.clone(),
        venue: if place_hidden { None } else { row.venue.clone() },
        address: if place_hidden { None } else { row.address.clone() },
        link: if place_hidden { None } else { row.link.clone() },
        where_for_going: row.where_for_going,
        place_hidden,
        starts_local: local(row.starts_at),
        ends_local: local(row.ends_at),
        remind: row.remind,
        can_manage: manages,
        can_see_going: insider,
    }))
}

/// Upcoming events, soonest first: everything that hasn't ended, optionally of one kind and online
/// or in person. The cursor is `seconds:id` of the last event shown.
pub async fn upcoming(
    viewer: Option<i64>,
    kind: Option<&str>,
    format: Option<&str>,
    after: Option<&str>,
) -> laravel::Result<(Vec<EventCard>, Option<String>)> {
    let now = laravel::now().timestamp();
    let viewer_id = viewer.unwrap_or(0);
    let kinds = match kind.filter(|kind| KINDS.contains(kind)) {
        Some(kind) => kind.to_owned(),
        None => KINDS.join(","),
    };
    let formats = match format {
        Some("online") => "true",
        Some("in_person") => "false",
        _ => "true,false",
    };
    let (after_at, after_id) = parse_cursor(after);
    let limit = PAGE_SIZE + 1;
    // Nothing that started over a week ago can still be on (`events_times`), which bounds the
    // index scan from below.
    let ids = db::query!(
        "SELECT e.id FROM events e \
         LEFT JOIN clubs c ON c.id = e.club_id \
         LEFT JOIN pages pg ON pg.id = e.page_id \
         WHERE e.suspended_at IS NULL AND e.cancelled_at IS NULL \
           AND e.starts_at > {now} - interval '7 days' AND e.ends_at > {now} \
           AND (e.starts_at, e.id) > ({after_at}, {after_id}) \
           AND e.kind = ANY(string_to_array({kinds}, ',')) \
           AND e.online = ANY(string_to_array({formats}, ',')::boolean[]) \
           AND (e.club_id IS NULL OR (c.suspended_at IS NULL AND (c.visibility = 'public' OR EXISTS ( \
                SELECT 1 FROM club_members cm WHERE cm.club_id = e.club_id AND cm.user_id = {viewer_id})))) \
           AND (e.page_id IS NULL OR pg.suspended_at IS NULL) \
         ORDER BY e.starts_at, e.id LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;

    page_of(ids, Reader::Fan(viewer)).await
}

/// The events a fan answered, soonest first, that haven't ended or been cancelled.
pub async fn answered_by(fan_id: i64, after: Option<&str>) -> laravel::Result<(Vec<EventCard>, Option<String>)> {
    let now = laravel::now().timestamp();
    let (after_at, after_id) = parse_cursor(after);
    let limit = PAGE_SIZE + 1;
    let ids = db::query!(
        "SELECT e.id FROM event_rsvps r JOIN events e ON e.id = r.event_id \
         WHERE r.user_id = {fan_id} AND e.suspended_at IS NULL AND e.cancelled_at IS NULL \
           AND e.ends_at > {now} AND (e.starts_at, e.id) > ({after_at}, {after_id}) \
         ORDER BY e.starts_at, e.id LIMIT {limit}"
    )
    .select_as::<i64>()
    .await?;

    page_of(ids, Reader::Fan(Some(fan_id))).await
}

/// A club's or a page's upcoming events, for its own page.
pub async fn hosted_by(club_id: Option<i64>, page_id: Option<i64>, reader: Reader) -> laravel::Result<Vec<EventCard>> {
    let (club_id, page_id) = (club_id.unwrap_or(0), page_id.unwrap_or(0));
    let now = laravel::now().timestamp();
    let ids = db::query!(
        "SELECT id FROM events \
         WHERE (club_id = {club_id} OR page_id = {page_id}) AND suspended_at IS NULL AND cancelled_at IS NULL \
           AND ends_at > {now} ORDER BY starts_at, id LIMIT 3"
    )
    .select_as::<i64>()
    .await?;

    Ok(hydrate(&ids, reader)
        .await?
        .iter()
        .map(|(row, _)| row.card(now))
        .collect())
}

async fn page_of(mut ids: Vec<i64>, reader: Reader) -> laravel::Result<(Vec<EventCard>, Option<String>)> {
    let more = ids.len() as i64 > PAGE_SIZE;
    ids.truncate(PAGE_SIZE as usize);
    let now = laravel::now().timestamp();
    let rows = hydrate(&ids, reader).await?;
    let next = match (more, rows.last()) {
        (true, Some((row, _))) => Some(format!("{}:{}", row.starts_at.as_second(), row.id)),
        _ => None,
    };

    Ok((rows.iter().map(|(row, _)| row.card(now)).collect(), next))
}

fn parse_cursor(cursor: Option<&str>) -> (Timestamp, i64) {
    cursor
        .and_then(|cursor| cursor.split_once(':'))
        .and_then(|(at, id)| Some((Timestamp::from_second(at.parse().ok()?).ok()?, id.parse().ok()?)))
        .unwrap_or((Timestamp::UNIX_EPOCH, 0))
}

/// The people going, for the host team and for others going. Banned fans drop out of the list
/// but stay in the count, as with club members, and so do fans a block stands between with the
/// reader (track B; `None` for staff), before the list is cut.
pub async fn going(event_id: i64, reader: Option<i64>) -> laravel::Result<Vec<PersonSummary>> {
    let visibility = Visibility::of(reader).await?;
    let hidden = visibility.everywhere();
    let ids = db::query!(
        "SELECT r.user_id FROM event_rsvps r JOIN users u ON u.id = r.user_id \
         WHERE r.event_id = {event_id} AND r.status = 'going' AND u.banned_at IS NULL \
           AND r.user_id <> ALL(string_to_array({hidden}, ',')::bigint[]) \
         ORDER BY r.created_at, r.user_id LIMIT {GOING_SHOWN}"
    )
    .select_as::<i64>()
    .await?;
    let people = User::query().filter(User::id.is_in(ids.clone())).get().await?;

    Ok(ids
        .iter()
        .filter_map(|id| people.iter().find(|person| person.id == *id))
        .map(PersonSummary::from)
        .collect())
}

/// The form for making or editing an event, as the website and the app send it.
#[laravel::input]
#[validate(authenticated)]
pub struct EventForm {
    #[validate(required, max_length(200))]
    pub title: String,
    #[validate(max_length(4000))]
    pub description: Option<String>,
    #[validate(required, one_of("screening", "meetup", "cosplay", "other"))]
    pub kind: String,
    #[validate(required, one_of("online", "in_person"))]
    pub format: String,
    /// The host's wall-clock start, as an `<input type="datetime-local">` sends it.
    #[validate(required, date_format("%Y-%m-%dT%H:%M"))]
    pub starts: String,
    #[validate(required, date_format("%Y-%m-%dT%H:%M"))]
    pub ends: String,
    #[validate(required, timezone)]
    pub time_zone: String,
    #[validate(max_length(160))]
    pub city: Option<String>,
    #[validate(max_length(240))]
    pub venue: Option<String>,
    #[validate(max_length(600))]
    pub address: Option<String>,
    #[validate(max_length(300))]
    pub link: Option<String>,
    pub where_for_going: Option<bool>,
    #[validate(min_value(1), max_value(100000))]
    pub capacity: Option<i32>,
    /// `club:{slug}` or `page:{slug}` to host as a club or a page; empty to host as yourself.
    #[validate(max_length(70))]
    pub host: Option<String>,
}

/// A checked form.
#[derive(Clone, Debug)]
pub struct Settings {
    title: String,
    description: String,
    kind: String,
    online: bool,
    starts_at: Timestamp,
    ends_at: Timestamp,
    time_zone: String,
    city: Option<String>,
    venue: Option<String>,
    address: Option<String>,
    link: Option<String>,
    where_for_going: bool,
    capacity: Option<i32>,
    host: Option<String>,
}

/// Checks what the form can't: lengths after cleaning, the times in the host's zone, and the
/// place that fits the format.
pub fn settings(form: EventForm) -> laravel::Result<Settings> {
    let title = one_line(&form.title);
    let length = title.chars().count();
    if !(3..=100).contains(&length) {
        invalid!(title => "Give the event a title of 3 to 100 characters.");
    }
    let description = posts::clean(form.description.as_deref().unwrap_or_default())
        .trim()
        .to_owned();
    if description.chars().count() > 2000 {
        invalid!(description => "Keep the description under 2,000 characters.");
    }

    let wall = |text: &str| civil::DateTime::strptime(LOCAL, text).and_then(|at| at.in_tz(&form.time_zone));
    let Ok(starts) = wall(&form.starts) else {
        invalid!(starts => "That start time doesn't exist.");
    };
    let Ok(ends) = wall(&form.ends) else {
        invalid!(ends => "That end time doesn't exist.");
    };
    let (starts_at, ends_at) = (starts.timestamp(), ends.timestamp());
    if ends_at <= starts_at {
        invalid!(ends => "The event has to end after it starts.");
    }
    if ends_at.duration_since(starts_at) > MAX_LENGTH {
        invalid!(ends => "An event can last a week at most.");
    }
    if starts_at.duration_since(laravel::now().timestamp()) > MAX_AHEAD {
        invalid!(starts => "Events can be planned up to two years ahead.");
    }

    let text = |value: Option<&str>, most: usize| {
        let value = one_line(value.unwrap_or_default());
        (!value.is_empty())
            .then_some(value)
            .filter(|value| value.chars().count() <= most)
    };
    let online = form.format == "online";
    let (city, venue, address, link) = match online {
        true => {
            let link = form.link.as_deref().map(str::trim).filter(|link| !link.is_empty());
            if let Some(link) = link
                && (!link.starts_with("https://") || link.len() > 300 || link.contains(char::is_whitespace))
            {
                invalid!(link => "Use an https:// link.");
            }
            (None, None, None, link.map(str::to_owned))
        }
        false => {
            let Some(city) = text(form.city.as_deref(), 80) else {
                invalid!(city => "Say which city it's in, in 80 characters or fewer.");
            };
            if form
                .venue
                .as_deref()
                .is_some_and(|venue| one_line(venue).chars().count() > 120)
            {
                invalid!(venue => "Keep the venue under 120 characters.");
            }
            if form
                .address
                .as_deref()
                .is_some_and(|address| one_line(address).chars().count() > 300)
            {
                invalid!(address => "Keep the address under 300 characters.");
            }
            (
                Some(city),
                text(form.venue.as_deref(), 120),
                text(form.address.as_deref(), 300),
                None,
            )
        }
    };

    Ok(Settings {
        title,
        description,
        kind: form.kind,
        online,
        starts_at,
        ends_at,
        time_zone: form.time_zone,
        city,
        venue,
        address,
        link,
        where_for_going: form.where_for_going.unwrap_or(false),
        capacity: form.capacity,
        host: form
            .host
            .map(|host| host.trim().to_owned())
            .filter(|host| !host.is_empty()),
    })
}

/// The clubs and pages a fan may host events as: clubs they moderate and pages they manage.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct HostChoice {
    /// `club:{slug}` or `page:{slug}`, as the form sends it.
    pub value: String,
    pub name: String,
}

pub async fn host_choices(fan_id: i64) -> laravel::Result<Vec<HostChoice>> {
    db::query!(
        "(SELECT 'club:' || c.slug AS value, c.name FROM club_members m JOIN clubs c ON c.id = m.club_id \
          WHERE m.user_id = {fan_id} AND m.role IN ('owner', 'moderator') AND c.suspended_at IS NULL \
          ORDER BY c.name LIMIT 20) \
         UNION ALL \
         (SELECT 'page:' || p.slug, p.name FROM page_managers m JOIN pages p ON p.id = m.page_id \
          WHERE m.user_id = {fan_id} AND p.suspended_at IS NULL ORDER BY p.name LIMIT 20)"
    )
    .select_as::<HostChoice>()
    .await
}

/// Makes an event. The fan must moderate the club or manage the page they host as.
pub async fn start(author: &User, settings: Settings) -> laravel::Result<i64> {
    let now = laravel::now().timestamp();
    if settings.starts_at <= laravel::now().timestamp() {
        invalid!(starts => "Pick a start time that hasn't passed yet.");
    }
    let (club_id, page_id) = hosting(author, settings.host.as_deref()).await?;
    let author_id = author.id;
    let hosting_now = db::query!(
        "SELECT count(*) FROM events WHERE user_id = {author_id} AND ends_at > {now} \
           AND cancelled_at IS NULL AND suspended_at IS NULL"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    if hosting_now >= MAX_UPCOMING {
        invalid!(title => format!("You can host up to {MAX_UPCOMING} upcoming events at once."));
    }
    let Settings {
        title,
        description,
        kind,
        online,
        starts_at,
        ends_at,
        time_zone,
        city,
        venue,
        address,
        link,
        where_for_going,
        capacity,
        ..
    } = settings;

    let id = db::query!(
        "INSERT INTO events (user_id, club_id, page_id, title, description, kind, online, starts_at, ends_at, \
                             time_zone, city, venue, address, link, where_for_going, capacity, created_at, updated_at) \
         VALUES ({author_id}, {club_id}, {page_id}, {title}, {description}, {kind}, {online}, {starts_at}, {ends_at}, \
                 {time_zone}, {city}, {venue}, {address}, {link}, {where_for_going}, {capacity}, {now}, {now}) \
         RETURNING id"
    )
    .scalar::<i64>()
    .await?
    .ok_or_else(|| laravel::abort(500))?;

    Ok(id)
}

async fn hosting(author: &User, host: Option<&str>) -> laravel::Result<(Option<i64>, Option<i64>)> {
    let Some(host) = host else {
        return Ok((None, None));
    };
    match host.split_once(':') {
        Some(("club", slug)) => {
            let club = Club::query().filter(Club::slug.eq(slug)).first().await?;
            if let Some(club) = club.filter(clubs::is_visible)
                && clubs::standing(club.id, Some(author.id)).await?.moderates()
            {
                return Ok((Some(club.id), None));
            }
            invalid!(host => "Only a club's owner and moderators can host its events.");
        }
        Some(("page", slug)) => {
            let page = Page::query().filter(Page::slug.eq(slug)).first().await?;
            if let Some(page) = page.filter(|page| !page.is_suspended())
                && pages::standing(page.id, Some(author.id)).await?.manages()
            {
                return Ok((None, Some(page.id)));
            }
            invalid!(host => "Only a page's managers can host its events.");
        }
        _ => invalid!(host => "Host it as yourself, a club or a page."),
    }
}

/// Saves the host team's changes. The host stays the same.
pub async fn update(event: &Event, settings: Settings) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    if event.is_cancelled() || event.has_ended() {
        invalid!(title => "A cancelled or finished event can't be changed.");
    }
    if settings.starts_at != event.starts_at && settings.starts_at <= laravel::now().timestamp() {
        invalid!(starts => "Pick a start time that hasn't passed yet.");
    }
    let event_id = event.id;
    let moved = settings.starts_at != event.starts_at || settings.ends_at != event.ends_at;
    let Settings {
        title,
        description,
        kind,
        online,
        starts_at,
        ends_at,
        time_zone,
        city,
        venue,
        address,
        link,
        where_for_going,
        capacity,
        ..
    } = settings;
    db::transaction(async |_| {
        let saved = db::query!(
            "UPDATE events SET title = {title}, description = {description}, kind = {kind}, online = {online}, \
                    starts_at = {starts_at}, ends_at = {ends_at}, time_zone = {time_zone}, city = {city}, venue = {venue}, \
                    address = {address}, link = {link}, where_for_going = {where_for_going}, capacity = {capacity}, \
                    updated_at = {now} \
             WHERE id = {event_id} AND cancelled_at IS NULL"
        )
        .update()
        .await?;
        // Track A: everyone who answered hears about the new time. The app reschedules its own
        // reminders from `reminders`, whose keys carry the start time.
        if moved && saved == 1 {
            tell_answered(event, News::EventMoved { event_id }).await?;
        }
        Ok(())
    })
    .await
}

/// Track A: news for the fans who answered, going or interested, but not the fan who made the
/// event. No actor: a club's or page's event speaks as the club or page.
async fn tell_answered(event: &Event, news: News) -> laravel::Result<()> {
    let (event_id, host_id) = (event.id, event.user_id);
    let fans = db::query!("SELECT user_id FROM event_rsvps WHERE event_id = {event_id} AND user_id <> {host_id}")
        .select_as::<i64>()
        .await?;
    notifications::tell(&fans, news).await
}

/// Track D: the new counts reach the fan who made the event and the fans who answered (the most
/// recent thousand), on their own channels, so an open event page keeps up without reloading.
/// Anyone else sees them on their next load. Ids and counts only, and best-effort: an answer that
/// committed isn't failed by a signal that couldn't be queued.
async fn signal_counts(event: &Event, answer: &Answer) -> laravel::Result<()> {
    let (event_id, host_id) = (event.id, event.user_id);
    let mut fans = db::query!(
        "SELECT user_id FROM event_rsvps WHERE event_id = {event_id} AND user_id <> {host_id} \
         ORDER BY updated_at DESC LIMIT 1000"
    )
    .select_as::<i64>()
    .await?;
    fans.push(host_id);
    let payload = json!({
        "event_id": event_id,
        "going_count": answer.going_count,
        "interested_count": answer.interested_count,
        "full": answer.full,
    });
    if let Err(error) = Signal::new("events.counts", fans, payload).dispatch().await {
        tracing::warn!("The event's counts weren't sent: {error}");
    }

    Ok(())
}

/// Cancels the event. Answers stay so the counts are right, but it takes no more.
pub async fn cancel(event: &Event) -> laravel::Result<bool> {
    let now = laravel::now().timestamp();
    let event_id = event.id;
    db::transaction(async |_| {
        let cancelled = db::query!(
            "UPDATE events SET cancelled_at = {now}, updated_at = {now} WHERE id = {event_id} AND cancelled_at IS NULL"
        )
        .update()
        .await?;
        // Track A: everyone who answered hears it's off, once.
        if cancelled == 1 {
            tell_answered(event, News::EventCancelled { event_id }).await?;
        }
        Ok(cancelled == 1)
    })
    .await
}

/// A fan's answer and the counts after it.
#[derive(Clone, Debug, Serialize)]
pub struct Answer {
    pub rsvp: Option<String>,
    pub remind: Option<bool>,
    pub going_count: i32,
    pub interested_count: i32,
    pub full: bool,
}

/// Answers going or interested, or changes reminders. The event's row is locked first, so answers
/// to one event queue up: the capacity check and both counts can't race.
pub async fn answer(event: &Event, fan: &User, status: &str, remind: Option<bool>) -> laravel::Result<Answer> {
    let now = laravel::now().timestamp();
    if event.is_cancelled() || event.has_ended() {
        invalid!(status => "This event isn't taking answers any more.");
    }
    let (event_id, user_id) = (event.id, fan.id);
    // Track B: across a block with the fan who hosts it, the event isn't there to answer, as a
    // post isn't. A club's or a page's event speaks as the club or page, so who made it is never
    // consulted: refusing would say who that was.
    if event.club_id.is_none() && event.page_id.is_none() && blocks::between(event.user_id, user_id).await? {
        return Err(laravel::abort(404));
    }
    let answer = db::transaction(async |_| {
        lock(event_id).await?;
        let old = db::query!("SELECT status FROM event_rsvps WHERE event_id = {event_id} AND user_id = {user_id}")
            .scalar::<String>()
            .await?;
        if old.as_deref() != Some(status) {
            let (going, interested) = moves(old.as_deref(), Some(status));
            let moved = db::query!(
                "UPDATE events SET going_count = going_count + {going}, interested_count = interested_count + {interested} \
                 WHERE id = {event_id} AND ({going} <= 0 OR capacity IS NULL OR going_count < capacity)"
            )
            .update()
            .await?;
            if moved == 0 {
                invalid!(status => "It's full. Mark yourself interested and keep an eye on it.");
            }
        }
        // Answering again without `remind` keeps what the fan chose before.
        let remind = db::query!(
            "INSERT INTO event_rsvps (event_id, user_id, status, remind, created_at, updated_at) \
             VALUES ({event_id}, {user_id}, {status}, coalesce({remind}, true), {now}, {now}) \
             ON CONFLICT (event_id, user_id) DO UPDATE SET status = EXCLUDED.status, \
                 remind = coalesce({remind}, event_rsvps.remind), updated_at = {now} \
             RETURNING remind"
        )
        .scalar::<bool>()
        .await?;
        counts(event_id, Some(status.to_owned()), remind).await
    })
    .await?;
    signal_counts(event, &answer).await?;

    Ok(answer)
}

/// Takes the fan's answer back.
pub async fn withdraw(event: &Event, fan: &User) -> laravel::Result<Answer> {
    let (event_id, user_id) = (event.id, fan.id);
    let answer = db::transaction(async |_| {
        lock(event_id).await?;
        let old =
            db::query!("DELETE FROM event_rsvps WHERE event_id = {event_id} AND user_id = {user_id} RETURNING status")
                .scalar::<String>()
                .await?;
        if old.is_some() {
            let (going, interested) = moves(old.as_deref(), None);
            db::query!(
                "UPDATE events SET going_count = greatest(going_count + {going}, 0), \
                        interested_count = greatest(interested_count + {interested}, 0) WHERE id = {event_id}"
            )
            .update()
            .await?;
        }
        counts(event_id, None, None).await
    })
    .await?;
    signal_counts(event, &answer).await?;

    Ok(answer)
}

async fn lock(event_id: i64) -> laravel::Result<()> {
    db::query!("SELECT id FROM events WHERE id = {event_id} FOR UPDATE")
        .scalar::<i64>()
        .await?;
    Ok(())
}

/// How the going and interested counts change when an answer goes from `old` to `new`.
fn moves(old: Option<&str>, new: Option<&str>) -> (i32, i32) {
    let count = |status: Option<&str>| match status {
        Some("going") => (1, 0),
        Some("interested") => (0, 1),
        _ => (0, 0),
    };
    let (old, new) = (count(old), count(new));
    (new.0 - old.0, new.1 - old.1)
}

async fn counts(event_id: i64, rsvp: Option<String>, remind: Option<bool>) -> laravel::Result<Answer> {
    let (going_count, interested_count, capacity) =
        db::query!("SELECT going_count, interested_count, capacity FROM events WHERE id = {event_id}")
            .select_one_as::<(i32, i32, Option<i32>)>()
            .await?
            .unwrap_or_default();

    Ok(Answer {
        rsvp,
        remind,
        going_count,
        interested_count,
        full: capacity.is_some_and(|capacity| going_count >= capacity),
    })
}

/// A local notification the app should schedule. The key changes when the time does, so the app
/// replaces a reminder for a moved event rather than keeping both.
#[derive(Clone, Debug, Serialize)]
pub struct Reminder {
    pub key: String,
    /// `day_before` or `hour_before`.
    pub kind: &'static str,
    pub at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Upcoming {
    #[serde(flatten)]
    pub event: EventCard,
    pub remind: bool,
    pub reminders: Vec<Reminder>,
}

/// Everything the app needs to keep a fan's reminders right: each event they answered in the next
/// 90 days, with the reminders to schedule. The app schedules what's new and cancels what's gone,
/// so a cancelled event, a withdrawn answer or reminders switched off all clear themselves.
pub async fn reminders(fan_id: i64) -> laravel::Result<Vec<Upcoming>> {
    let now = laravel::now().timestamp();
    let ids = db::query!(
        "SELECT e.id FROM event_rsvps r JOIN events e ON e.id = r.event_id \
         WHERE r.user_id = {fan_id} AND e.suspended_at IS NULL AND e.cancelled_at IS NULL \
           AND e.ends_at > {now} AND e.starts_at < {now} + interval '90 days' \
         ORDER BY e.starts_at, e.id LIMIT 200"
    )
    .select_as::<i64>()
    .await?;

    Ok(hydrate(&ids, Reader::Fan(Some(fan_id)))
        .await?
        .iter()
        .map(|(row, _)| {
            let remind = row.remind.unwrap_or(true);
            let reminders = [("day_before", 24), ("hour_before", 1)]
                .into_iter()
                .filter(|_| remind)
                .map(|(kind, hours)| (kind, row.starts_at - SignedDuration::from_hours(hours)))
                .filter(|(_, at)| *at > now)
                .map(|(kind, at)| Reminder {
                    key: format!("event-{}-{kind}-{}", row.id, row.starts_at.as_second()),
                    kind,
                    at: iso(at),
                })
                .collect();
            Upcoming {
                event: row.card(now),
                remind,
                reminders,
            }
        })
        .collect())
}

/// A row in The Desk's list of events.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct DeskRow {
    pub id: i64,
    pub title: String,
    pub kind: String,
    pub online: bool,
    pub city: Option<String>,
    pub starts_at: Timestamp,
    pub host: String,
    pub made_by: String,
    pub going_count: i32,
    pub cancelled: bool,
    pub suspended: bool,
}

/// Every event for staff, newest first: all, upcoming, past, cancelled or suspended, by title.
pub async fn for_desk(
    q: Option<&str>,
    state: &str,
    before: Option<i64>,
) -> laravel::Result<(Vec<DeskRow>, Option<i64>)> {
    let now = laravel::now().timestamp();
    let before = before.unwrap_or(i64::MAX);
    let pattern = match q.map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => crate::actions::browse::title_pattern(q),
        None => "%".to_owned(),
    };
    let limit = PAGE_SIZE + 1;
    let mut rows = db::query!(
        "SELECT e.id, e.title, e.kind, e.online, e.city, e.starts_at, \
                coalesce(c.name, pg.name, '@' || u.handle) AS host, u.handle AS made_by, e.going_count, \
                (e.cancelled_at IS NOT NULL) AS cancelled, (e.suspended_at IS NOT NULL) AS suspended \
         FROM events e JOIN users u ON u.id = e.user_id \
         LEFT JOIN clubs c ON c.id = e.club_id LEFT JOIN pages pg ON pg.id = e.page_id \
         WHERE e.id < {before} AND lower(e.title) LIKE {pattern} \
           AND CASE {state} \
                 WHEN 'upcoming' THEN e.ends_at > {now} AND e.cancelled_at IS NULL AND e.suspended_at IS NULL \
                 WHEN 'past' THEN e.ends_at <= {now} \
                 WHEN 'cancelled' THEN e.cancelled_at IS NOT NULL \
                 WHEN 'suspended' THEN e.suspended_at IS NOT NULL \
                 ELSE true END \
         ORDER BY e.id DESC LIMIT {limit}"
    )
    .select_as::<DeskRow>()
    .await?;
    let next = match rows.len() as i64 > PAGE_SIZE {
        true => {
            rows.truncate(PAGE_SIZE as usize);
            rows.last().map(|row| row.id)
        }
        false => None,
    };

    Ok((rows, next))
}

/// Who made the event, for staff.
pub async fn made_by(event: &Event) -> laravel::Result<Option<PersonSummary>> {
    Ok(User::find(event.user_id).await?.as_ref().map(PersonSummary::from))
}

pub async fn suspend(staff: &User, event: &Event, reason: &str, request: &Request) -> laravel::Result<bool> {
    let now = laravel::now().timestamp();
    let (event_id, staff_id) = (event.id, staff.id);
    db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE events SET suspended_at = {now}, suspended_by = {staff_id}, suspension_reason = {reason}, \
                    updated_at = {now} WHERE id = {event_id} AND suspended_at IS NULL"
        )
        .update()
        .await?;
        if changed == 1 {
            audit::record(
                staff,
                "event.suspended",
                ("event", event_id),
                json!({ "reason": reason }),
                Some(request),
            )
            .await?;
        }
        Ok(changed == 1)
    })
    .await
}

pub async fn unsuspend(staff: &User, event: &Event, request: &Request) -> laravel::Result<bool> {
    let now = laravel::now().timestamp();
    let event_id = event.id;
    db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE events SET suspended_at = NULL, suspended_by = NULL, suspension_reason = NULL, updated_at = {now} \
             WHERE id = {event_id} AND suspended_at IS NOT NULL"
        )
        .update()
        .await?;
        if changed == 1 {
            audit::record(
                staff,
                "event.unsuspended",
                ("event", event_id),
                json!({}),
                Some(request),
            )
            .await?;
        }
        Ok(changed == 1)
    })
    .await
}
