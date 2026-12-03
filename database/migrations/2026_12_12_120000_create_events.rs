use laravel::db::AnyTransaction;

/// Events: screenings, meetups and cosplay gatherings, online or in person, hosted by a fan, a
/// club or a page. Fans answer going or interested; going counts against an optional capacity.
///
/// Times are stored in UTC with the host's IANA time zone beside them, so a screening at 21:00 in
/// Tokyo stays 21:00 in Tokyo across a daylight saving change anywhere else. An in-person event's
/// city is public; its venue, address and an online event's link can be kept for people going.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("events", |table| {
            table.id();
            // The fan who made it. For a club's or a page's event they stay private to fans.
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("club_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("page_id").nullable().constrained().cascade_on_delete();
            table.string("title").length(100);
            table.string("description").length(2000).default("");
            table.string("kind").length(12);
            table.boolean("online");
            table.timestamp("starts_at");
            table.timestamp("ends_at");
            table.string("time_zone").length(64);
            table.string("city").length(80).nullable();
            table.string("venue").length(120).nullable();
            table.string("address").length(300).nullable();
            table.string("link").length(300).nullable();
            table.boolean("where_for_going").default(false);
            table.integer("capacity").nullable();
            table.integer("going_count").default(0);
            table.integer("interested_count").default(0);
            table.timestamp("cancelled_at").nullable();
            table.timestamp("suspended_at").nullable();
            table.foreign_id("suspended_by").nullable().references("users").null_on_delete();
            table.string("suspension_reason").length(300).nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("event_rsvps", |table| {
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("status").length(10);
            // Whether the app should schedule reminders for this event.
            table.boolean("remind").default(true);
            table.timestamps();
            table.primary(["event_id", "user_id"]);
        })
        .await?;

    for statement in [
        "ALTER TABLE events ADD CONSTRAINT events_one_host CHECK (club_id IS NULL OR page_id IS NULL)",
        "ALTER TABLE events ADD CONSTRAINT events_kind CHECK (kind IN ('screening', 'meetup', 'cosplay', 'other'))",
        "ALTER TABLE events ADD CONSTRAINT events_title_length CHECK (char_length(btrim(title)) BETWEEN 3 AND 100)",
        // An event ends after it starts and lasts a week at most, which also bounds the upcoming
        // list's index scan: nothing that started more than a week ago can still be on.
        "ALTER TABLE events ADD CONSTRAINT events_times \
         CHECK (ends_at > starts_at AND ends_at <= starts_at + interval '7 days')",
        "ALTER TABLE events ADD CONSTRAINT events_place CHECK ( \
             (online AND city IS NULL AND venue IS NULL AND address IS NULL) \
             OR (NOT online AND city IS NOT NULL AND link IS NULL))",
        "ALTER TABLE events ADD CONSTRAINT events_link_https CHECK (link IS NULL OR link ~ '^https://')",
        "ALTER TABLE events ADD CONSTRAINT events_capacity CHECK (capacity IS NULL OR capacity BETWEEN 1 AND 100000)",
        "ALTER TABLE events ADD CONSTRAINT events_counts CHECK (going_count >= 0 AND interested_count >= 0)",
        // Upcoming: soonest first, open events only.
        "CREATE INDEX events_upcoming_index ON events (starts_at, id) \
         WHERE suspended_at IS NULL AND cancelled_at IS NULL",
        "CREATE INDEX events_club_index ON events (club_id, starts_at) WHERE club_id IS NOT NULL",
        "CREATE INDEX events_page_index ON events (page_id, starts_at) WHERE page_id IS NOT NULL",
        "CREATE INDEX events_user_index ON events (user_id, starts_at)",
        "CREATE INDEX events_title_trgm_index ON events USING gin (lower(title) gin_trgm_ops)",
        "ALTER TABLE event_rsvps ADD CONSTRAINT event_rsvps_status CHECK (status IN ('going', 'interested'))",
        // A fan's own events, for the app's reminders, and the going list.
        "CREATE INDEX event_rsvps_user_index ON event_rsvps (user_id, event_id)",
        "CREATE INDEX event_rsvps_going_index ON event_rsvps (event_id, created_at) WHERE status = 'going'",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
