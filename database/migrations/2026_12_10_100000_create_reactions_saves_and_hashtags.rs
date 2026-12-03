use laravel::db::AnyTransaction;

/// Track A: reactions on posts and comments, saved posts, and hashtags (docs/13).
///
/// - A fan holds at most one reaction per post or comment (the primary key), from a fixed set of
///   six. Counts per kind live in their own small tables, changed in the same transaction as the
///   reaction, so a busy post's reactions never wait on its comments' lock on the post's row.
/// - Saved posts are private to whoever saved them, listed newest saved first.
/// - Hashtags are kept lowercase and compared byte by byte (`COLLATE "C"`), so a prefix search is
///   an index range scan. Staff hide abusive ones rather than delete them; a hidden tag keeps its
///   posts, it just has no page and never trends.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        "CREATE TABLE post_reactions ( \
            post_id bigint NOT NULL REFERENCES posts (id) ON DELETE CASCADE, \
            user_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
            kind text NOT NULL CHECK (kind IN ('doki', 'toutoi', 'waku', 'www', 'gusun', 'gogogo')), \
            created_at timestamp NOT NULL DEFAULT now(), \
            PRIMARY KEY (post_id, user_id))",
        "CREATE INDEX post_reactions_user_index ON post_reactions (user_id)",
        "CREATE TABLE post_reaction_counts ( \
            post_id bigint NOT NULL REFERENCES posts (id) ON DELETE CASCADE, \
            kind text NOT NULL, \
            count integer NOT NULL DEFAULT 0 CHECK (count >= 0), \
            PRIMARY KEY (post_id, kind))",
        "CREATE TABLE comment_reactions ( \
            comment_id bigint NOT NULL REFERENCES comments (id) ON DELETE CASCADE, \
            user_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
            kind text NOT NULL CHECK (kind IN ('doki', 'toutoi', 'waku', 'www', 'gusun', 'gogogo')), \
            created_at timestamp NOT NULL DEFAULT now(), \
            PRIMARY KEY (comment_id, user_id))",
        "CREATE INDEX comment_reactions_user_index ON comment_reactions (user_id)",
        "CREATE TABLE comment_reaction_counts ( \
            comment_id bigint NOT NULL REFERENCES comments (id) ON DELETE CASCADE, \
            kind text NOT NULL, \
            count integer NOT NULL DEFAULT 0 CHECK (count >= 0), \
            PRIMARY KEY (comment_id, kind))",
        "CREATE TABLE saved_posts ( \
            id bigserial PRIMARY KEY, \
            user_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE, \
            post_id bigint NOT NULL REFERENCES posts (id) ON DELETE CASCADE, \
            created_at timestamp NOT NULL DEFAULT now(), \
            UNIQUE (user_id, post_id))",
        // A fan's saved list, newest saved first; and deleting a post cascades through post_id.
        "CREATE INDEX saved_posts_list_index ON saved_posts (user_id, id DESC)",
        "CREATE INDEX saved_posts_post_index ON saved_posts (post_id)",
        "CREATE TABLE hashtags ( \
            id bigserial PRIMARY KEY, \
            name text COLLATE \"C\" NOT NULL UNIQUE CHECK (char_length(name) BETWEEN 1 AND 50 AND name = lower(name)), \
            posts_count integer NOT NULL DEFAULT 0 CHECK (posts_count >= 0), \
            last_used_at timestamp, \
            hidden_at timestamp, \
            hidden_by bigint REFERENCES users (id) ON DELETE SET NULL, \
            hidden_reason varchar(300), \
            created_at timestamp NOT NULL DEFAULT now())",
        "CREATE INDEX hashtags_hidden_index ON hashtags (id DESC) WHERE hidden_at IS NOT NULL",
        // created_at copies the post's, so trending (docs/15) reads recent tags without the posts.
        "CREATE TABLE post_hashtags ( \
            hashtag_id bigint NOT NULL REFERENCES hashtags (id) ON DELETE CASCADE, \
            post_id bigint NOT NULL REFERENCES posts (id) ON DELETE CASCADE, \
            created_at timestamp NOT NULL DEFAULT now(), \
            PRIMARY KEY (hashtag_id, post_id))",
        "CREATE INDEX post_hashtags_post_index ON post_hashtags (post_id)",
        "CREATE INDEX post_hashtags_recent_index ON post_hashtags (created_at, hashtag_id)",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
