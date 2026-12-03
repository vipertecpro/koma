use laravel::db::AnyTransaction;

/// Pages: a studio, a creator or a fan group speaking as itself. A page has managers (one of them
/// the owner), followers and posts written as the page. Staff verify pages that are who they say
/// they are, from a request with evidence, and suspend pages that break the rules.
///
/// Like clubs, the owner is the manager whose role is `owner`, kept unique by a partial index.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("pages", |table| {
            table.id();
            table.string("slug").length(60).unique();
            table.string("name").length(60);
            table.string("kind").length(10);
            table.string("about").length(1000).default("");
            table.string("website").length(200).nullable();
            table.integer("followers_count").default(0);
            table.timestamp("verified_at").nullable();
            table.foreign_id("verified_by").nullable().references("users").null_on_delete();
            table.timestamp("suspended_at").nullable();
            table.foreign_id("suspended_by").nullable().references("users").null_on_delete();
            table.string("suspension_reason").length(300).nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("page_managers", |table| {
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").length(10).default("manager");
            table.timestamp("created_at").use_current();

            table.primary(["page_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("page_follows", |table| {
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamp("created_at").use_current();

            table.primary(["page_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("page_verifications", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.foreign_id("requested_by").nullable().references("users").null_on_delete();
            table.text("evidence");
            table.string("status").length(10).default("pending");
            table.foreign_id("reviewed_by").nullable().references("users").null_on_delete();
            table.timestamp("reviewed_at").nullable();
            table.string("note").length(300).nullable();
            table.timestamp("created_at").use_current();
        })
        .await?;

    for statement in [
        "ALTER TABLE pages ADD CONSTRAINT pages_kind CHECK (kind IN ('studio', 'creator', 'fan_group'))",
        "ALTER TABLE pages ADD CONSTRAINT pages_slug_shape CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$')",
        "ALTER TABLE pages ADD CONSTRAINT pages_name_length CHECK (char_length(btrim(name)) BETWEEN 2 AND 60)",
        "ALTER TABLE pages ADD CONSTRAINT pages_website_https CHECK (website IS NULL OR website ~ '^https://')",
        "ALTER TABLE pages ADD CONSTRAINT pages_followers_count CHECK (followers_count >= 0)",
        // Browse: the most-followed open pages first, all of them or one kind.
        "CREATE INDEX pages_popular_index ON pages (followers_count DESC, id DESC) WHERE suspended_at IS NULL",
        "CREATE INDEX pages_kind_index ON pages (kind, followers_count DESC, id DESC) WHERE suspended_at IS NULL",
        "CREATE INDEX pages_name_trgm_index ON pages USING gin (lower(name) gin_trgm_ops)",
        "ALTER TABLE page_managers ADD CONSTRAINT page_managers_role CHECK (role IN ('owner', 'manager'))",
        "CREATE UNIQUE INDEX page_managers_one_owner ON page_managers (page_id) WHERE role = 'owner'",
        "CREATE INDEX page_managers_user_index ON page_managers (user_id)",
        "CREATE INDEX page_follows_user_index ON page_follows (user_id, created_at DESC)",
        "ALTER TABLE page_verifications ADD CONSTRAINT page_verifications_status \
         CHECK (status IN ('pending', 'approved', 'declined'))",
        "ALTER TABLE page_verifications ADD CONSTRAINT page_verifications_evidence \
         CHECK (char_length(btrim(evidence)) BETWEEN 1 AND 1000)",
        // One open request per page; the Desk's queue reads the oldest first.
        "CREATE UNIQUE INDEX page_verifications_one_pending ON page_verifications (page_id) WHERE status = 'pending'",
        "CREATE INDEX page_verifications_queue_index ON page_verifications (status, id)",
        // A post written as a page. A post belongs to a club or a page, never both.
        "ALTER TABLE posts ADD COLUMN page_id bigint REFERENCES pages (id) ON DELETE CASCADE",
        "ALTER TABLE posts ADD CONSTRAINT posts_one_place CHECK (club_id IS NULL OR page_id IS NULL)",
        "CREATE INDEX posts_page_index ON posts (page_id, id DESC) WHERE removed_at IS NULL AND page_id IS NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
