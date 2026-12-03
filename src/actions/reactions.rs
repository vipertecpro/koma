//! Reactions on posts and comments: one per fan per post or comment, from Koma's fixed six.
//!
//! Counts per kind sit in their own small tables and change in the same transaction as the
//! reaction. A fan's reaction row is upserted in one statement that reports what it replaced, so
//! a double tap, two devices at once or a change of mind each move the counts exactly once
//! (docs/13).

use std::collections::HashMap;

use laravel::db;
use serde::Serialize;

use crate::actions::notifications::{self, About};
use crate::models::User;

/// ドキドキ, 尊い, ワクワク, ｗｗｗ, ぐすん and ゴゴゴ. The website draws them from `REACTIONS` in
/// `@koma/ui`; the database checks the same list.
pub const KINDS: [&str; 6] = ["doki", "toutoi", "waku", "www", "gusun", "gogogo"];

/// What a reaction is on.
#[derive(Clone, Copy, Debug)]
pub enum Subject {
    Post(i64),
    Comment(i64),
}

/// How many fans reacted one way.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Tally {
    pub kind: String,
    pub count: i32,
}

/// Which counts `tallies` reads.
#[derive(Clone, Copy, Debug)]
pub enum On {
    Posts,
    Comments,
}

/// A post's or comment's reactions after a change, as the website and the app receive them.
#[derive(Clone, Debug, Serialize)]
pub struct Reactions {
    pub mine: Option<String>,
    pub counts: Vec<Tally>,
}

/// The reaction a fan sends, from the website or the app.
#[laravel::input]
#[validate(authenticated)]
pub struct ReactionForm {
    #[validate(required, one_of("doki", "toutoi", "waku", "www", "gusun", "gogogo"))]
    pub kind: String,
}

#[derive(db::FromRow)]
struct Replaced {
    was: Option<String>,
}

/// Sets the fan's reaction. Reacting the same way twice changes nothing; another kind replaces
/// the first. True when something changed, which is when the author hears of it.
pub async fn react(fan: &User, subject: Subject, kind: &str) -> laravel::Result<bool> {
    let user_id = fan.id;

    db::transaction(async |_| {
        // Postgres 18's RETURNING old: no row when nothing changed, `was` NULL for a new reaction.
        let replaced = match subject {
            Subject::Post(id) => {
                db::query!(
                    "INSERT INTO post_reactions (post_id, user_id, kind, created_at) VALUES ({id}, {user_id}, {kind}, now()) \
                     ON CONFLICT (post_id, user_id) DO UPDATE SET kind = EXCLUDED.kind, created_at = now() \
                     WHERE post_reactions.kind <> EXCLUDED.kind \
                     RETURNING old.kind AS was"
                )
                .select_as::<Replaced>()
                .await?
            }
            Subject::Comment(id) => {
                db::query!(
                    "INSERT INTO comment_reactions (comment_id, user_id, kind, created_at) VALUES ({id}, {user_id}, {kind}, now()) \
                     ON CONFLICT (comment_id, user_id) DO UPDATE SET kind = EXCLUDED.kind, created_at = now() \
                     WHERE comment_reactions.kind <> EXCLUDED.kind \
                     RETURNING old.kind AS was"
                )
                .select_as::<Replaced>()
                .await?
            }
        };
        let Some(Replaced { was }) = replaced.into_iter().next() else {
            return Ok(false);
        };
        if was.is_none() {
            tell_author(fan, subject).await?;
        }

        let mut changes = vec![(kind.to_owned(), 1)];
        changes.extend(was.map(|was| (was, -1)));
        count(subject, changes).await?;

        Ok(true)
    })
    .await
}

/// A new reaction tells the post's or comment's author; changing a reaction's kind doesn't.
async fn tell_author(fan: &User, subject: Subject) -> laravel::Result<()> {
    let (author, about) = match subject {
        Subject::Post(post_id) => (
            db::query!("SELECT user_id FROM posts WHERE id = {post_id}")
                .scalar::<i64>()
                .await?,
            About::PostReaction { post_id },
        ),
        Subject::Comment(comment_id) => {
            let rows = db::query!("SELECT user_id, post_id FROM comments WHERE id = {comment_id}")
                .select()
                .await?;
            let Some(row) = rows.first() else {
                return Ok(());
            };
            let post_id = row.try_get::<i64>(1)?;
            (
                Some(row.try_get::<i64>(0)?),
                About::CommentReaction { post_id, comment_id },
            )
        }
    };

    match author {
        Some(author) => notifications::notify(author, fan, about).await,
        None => Ok(()),
    }
}

/// Takes the fan's reaction back, if they had one.
pub async fn unreact(fan: &User, subject: Subject) -> laravel::Result<()> {
    let user_id = fan.id;

    db::transaction(async |_| {
        let was = match subject {
            Subject::Post(id) => {
                db::query!("DELETE FROM post_reactions WHERE post_id = {id} AND user_id = {user_id} RETURNING kind")
                    .scalar::<String>()
                    .await?
            }
            Subject::Comment(id) => {
                db::query!(
                    "DELETE FROM comment_reactions WHERE comment_id = {id} AND user_id = {user_id} RETURNING kind"
                )
                .scalar::<String>()
                .await?
            }
        };
        if let Some(was) = was {
            count(subject, vec![(was, -1)]).await?;
        }

        Ok(())
    })
    .await
}

/// Applies count changes in kind order, so two fans swapping kinds on one post lock the same
/// rows in the same order and never deadlock.
async fn count(subject: Subject, mut changes: Vec<(String, i32)>) -> laravel::Result<()> {
    changes.sort();
    for (kind, by) in changes {
        match subject {
            Subject::Post(id) => {
                db::query!(
                    "INSERT INTO post_reaction_counts (post_id, kind, count) VALUES ({id}, {kind}, greatest({by}, 0)) \
                     ON CONFLICT (post_id, kind) DO UPDATE SET count = greatest(post_reaction_counts.count + {by}, 0)"
                )
                .statement()
                .await?;
            }
            Subject::Comment(id) => {
                db::query!(
                    "INSERT INTO comment_reaction_counts (comment_id, kind, count) VALUES ({id}, {kind}, greatest({by}, 0)) \
                     ON CONFLICT (comment_id, kind) DO UPDATE SET count = greatest(comment_reaction_counts.count + {by}, 0)"
                )
                .statement()
                .await?;
            }
        }
    }

    Ok(())
}

/// The fan's reaction and the counts, read after a change.
pub async fn of(fan: &User, subject: Subject) -> laravel::Result<Reactions> {
    let user_id = fan.id;
    let (mine, counts) = match subject {
        Subject::Post(id) => (
            db::query!("SELECT kind FROM post_reactions WHERE post_id = {id} AND user_id = {user_id}")
                .scalar::<String>()
                .await?,
            tallies(On::Posts, &[id]).await?.remove(&id),
        ),
        Subject::Comment(id) => (
            db::query!("SELECT kind FROM comment_reactions WHERE comment_id = {id} AND user_id = {user_id}")
                .scalar::<String>()
                .await?,
            tallies(On::Comments, &[id]).await?.remove(&id),
        ),
    };

    Ok(Reactions {
        mine,
        counts: counts.unwrap_or_default(),
    })
}

#[derive(db::FromRow)]
struct CountRow {
    subject_id: i64,
    kind: String,
    count: i32,
}

/// The counts for a page of posts or comments, most used first, leaving out kinds nobody chose.
/// One array parameter, so one cached plan serves every page.
pub async fn tallies(on: On, ids: &[i64]) -> laravel::Result<HashMap<i64, Vec<Tally>>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }

    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let rows = match on {
        On::Posts => {
            db::query!(
                "SELECT post_id AS subject_id, kind, count FROM post_reaction_counts \
                 WHERE post_id = ANY(string_to_array({list}, ',')::bigint[]) AND count > 0 \
                 ORDER BY post_id, count DESC, kind"
            )
            .select_as::<CountRow>()
            .await?
        }
        On::Comments => {
            db::query!(
                "SELECT comment_id AS subject_id, kind, count FROM comment_reaction_counts \
                 WHERE comment_id = ANY(string_to_array({list}, ',')::bigint[]) AND count > 0 \
                 ORDER BY comment_id, count DESC, kind"
            )
            .select_as::<CountRow>()
            .await?
        }
    };

    let mut tallies: HashMap<i64, Vec<Tally>> = HashMap::new();
    for row in rows {
        tallies.entry(row.subject_id).or_default().push(Tally {
            kind: row.kind,
            count: row.count,
        });
    }

    Ok(tallies)
}

/// What the counts mean, in SQL, for `koma:recount`: the reactions that exist.
pub const RECOUNT: [&str; 2] = [
    "WITH actual AS (SELECT post_id, kind, count(*)::int AS n FROM post_reactions GROUP BY post_id, kind), \
          fixed AS ( \
            INSERT INTO post_reaction_counts (post_id, kind, count) \
            SELECT coalesce(a.post_id, c.post_id), coalesce(a.kind, c.kind), coalesce(a.n, 0) \
            FROM actual a FULL JOIN post_reaction_counts c ON c.post_id = a.post_id AND c.kind = a.kind \
            WHERE c.count IS DISTINCT FROM coalesce(a.n, 0) \
            ON CONFLICT (post_id, kind) DO UPDATE SET count = EXCLUDED.count RETURNING 1) \
     SELECT count(*) FROM fixed",
    "WITH actual AS (SELECT comment_id, kind, count(*)::int AS n FROM comment_reactions GROUP BY comment_id, kind), \
          fixed AS ( \
            INSERT INTO comment_reaction_counts (comment_id, kind, count) \
            SELECT coalesce(a.comment_id, c.comment_id), coalesce(a.kind, c.kind), coalesce(a.n, 0) \
            FROM actual a FULL JOIN comment_reaction_counts c ON c.comment_id = a.comment_id AND c.kind = a.kind \
            WHERE c.count IS DISTINCT FROM coalesce(a.n, 0) \
            ON CONFLICT (comment_id, kind) DO UPDATE SET count = EXCLUDED.count RETURNING 1) \
     SELECT count(*) FROM fixed",
];
