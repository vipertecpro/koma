use laravel::db::AnyTransaction;

/// Rules: words, sites and spoiler keywords staff don't want posted. Each rule either refuses the
/// post or comment outright, with a message saying what to change, or lets it through held: hidden
/// from everyone but its author and staff until a moderator decides it on the Proof desk.
///
/// A held post or comment is written already taken down (`removed_at` set, no `removed_by`) and
/// marked `held`, so every page that hides removed things hides it too, with no new filter to
/// forget. The hold also files a report with no reporter, marked `held`, so it waits in the same
/// queue as fans' reports and is decided the same way. `rule_id` says which rule held it, for the
/// rules page's counts; the report's note keeps the rule's words, so the case still reads after
/// the rule goes.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        "CREATE TABLE rules ( \
             id bigserial PRIMARY KEY, \
             kind text NOT NULL, \
             pattern text NOT NULL, \
             action text NOT NULL, \
             note text, \
             created_by bigint REFERENCES users (id) ON DELETE SET NULL, \
             created_at timestamptz NOT NULL DEFAULT now(), \
             CONSTRAINT rules_kind_check CHECK (kind IN ('word', 'link', 'spoiler')), \
             CONSTRAINT rules_action_check CHECK (action IN ('refuse', 'hold')), \
             CONSTRAINT rules_pattern_length CHECK (char_length(pattern) BETWEEN 1 AND 100), \
             CONSTRAINT rules_note_length CHECK (char_length(note) <= 300))",
        // One rule per word or site of each kind: adding it again is refused, not stacked. The
        // code stores patterns already folded to lower case, so "Spoiler" and "spoiler" are one.
        "CREATE UNIQUE INDEX rules_pattern_index ON rules (kind, pattern)",
        "ALTER TABLE posts ADD COLUMN held boolean NOT NULL DEFAULT false",
        "ALTER TABLE posts ADD CONSTRAINT posts_held_check CHECK (NOT held OR removed_at IS NOT NULL)",
        "ALTER TABLE comments ADD COLUMN held boolean NOT NULL DEFAULT false",
        "ALTER TABLE comments ADD CONSTRAINT comments_held_check CHECK (NOT held OR removed_at IS NOT NULL)",
        "ALTER TABLE reports ADD COLUMN held boolean NOT NULL DEFAULT false",
        "ALTER TABLE reports ADD COLUMN rule_id bigint REFERENCES rules (id) ON DELETE SET NULL",
        // A hold comes from Koma's rules, not from a fan.
        "ALTER TABLE reports ADD CONSTRAINT reports_held_check CHECK (NOT held OR reporter_id IS NULL)",
        "CREATE INDEX reports_rule_index ON reports (rule_id) WHERE rule_id IS NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
