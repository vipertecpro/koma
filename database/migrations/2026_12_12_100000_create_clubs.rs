use laravel::db::AnyTransaction;

/// Clubs: fans gathered around a show or a shared love, with an owner, moderators and members, a
/// notice board and a feed of posts made in the club. A private club's name and description are
/// listed, but its posts, notices and members are for members only, and joining is by request.
///
/// There is no `owner_id`: the owner is the member whose role is `owner`, and a unique partial
/// index makes sure every club has at most one. Staff suspend a club rather than delete it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("clubs", |table| {
            table.id();
            table.string("slug").length(60).unique();
            table.string("name").length(60);
            table.string("description").length(500).default("");
            table.string("visibility").length(10).default("public");
            table.foreign_id("series_id").nullable().references("series").null_on_delete();
            table.integer("members_count").default(0);
            table.timestamp("suspended_at").nullable();
            table.foreign_id("suspended_by").nullable().references("users").null_on_delete();
            table.string("suspension_reason").length(300).nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("club_members", |table| {
            table.foreign_id("club_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").length(10).default("member");
            table.timestamp("created_at").use_current();

            table.primary(["club_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("club_requests", |table| {
            table.foreign_id("club_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("message").length(300).default("");
            table.timestamp("created_at").use_current();

            table.primary(["club_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("club_notices", |table| {
            table.id();
            table.foreign_id("club_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("title").length(120);
            table.text("body");
            table.boolean("pinned").default(false);
            table.timestamp("created_at").use_current();
        })
        .await?;

    for statement in [
        "ALTER TABLE clubs ADD CONSTRAINT clubs_visibility CHECK (visibility IN ('public', 'private'))",
        "ALTER TABLE clubs ADD CONSTRAINT clubs_slug_shape CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$')",
        "ALTER TABLE clubs ADD CONSTRAINT clubs_name_length CHECK (char_length(btrim(name)) BETWEEN 3 AND 60)",
        "ALTER TABLE clubs ADD CONSTRAINT clubs_members_count CHECK (members_count >= 0)",
        // Browse: the biggest open clubs first, and the clubs about one series.
        "CREATE INDEX clubs_popular_index ON clubs (members_count DESC, id) WHERE suspended_at IS NULL",
        "CREATE INDEX clubs_series_index ON clubs (series_id, members_count DESC) \
         WHERE suspended_at IS NULL AND series_id IS NOT NULL",
        "CREATE INDEX clubs_name_trgm_index ON clubs USING gin (lower(name) gin_trgm_ops)",
        "CREATE INDEX clubs_suspended_index ON clubs (suspended_at DESC) WHERE suspended_at IS NOT NULL",
        "ALTER TABLE club_members ADD CONSTRAINT club_members_role CHECK (role IN ('owner', 'moderator', 'member'))",
        "CREATE UNIQUE INDEX club_members_one_owner ON club_members (club_id) WHERE role = 'owner'",
        // "My clubs", and deleting a fan cascading through their memberships.
        "CREATE INDEX club_members_user_index ON club_members (user_id, created_at DESC)",
        "CREATE INDEX club_requests_user_index ON club_requests (user_id)",
        "ALTER TABLE club_notices ADD CONSTRAINT club_notices_body CHECK (char_length(body) <= 1000)",
        "ALTER TABLE club_notices ADD CONSTRAINT club_notices_title CHECK (char_length(btrim(title)) > 0)",
        "CREATE INDEX club_notices_board_index ON club_notices (club_id, pinned DESC, id DESC)",
        // A post made in a club. Deleting a club (staff only, by hand) takes its posts with it.
        "ALTER TABLE posts ADD COLUMN club_id bigint REFERENCES clubs (id) ON DELETE CASCADE",
        "CREATE INDEX posts_club_index ON posts (club_id, id DESC) WHERE removed_at IS NULL AND club_id IS NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
