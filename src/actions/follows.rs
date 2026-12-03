use laravel::db;
use laravel::validation::invalid;

use crate::actions::blocks;
use crate::actions::feed::MAX_FOLLOWS;
use crate::actions::notifications::{self, About};
use crate::models::User;

/// Follows `followee` as `follower`. Following twice, or yourself, changes nothing, and neither
/// does following across a block. The counters move in the same transaction as the row, so they
/// never drift from the truth.
///
/// A fan follows at most 2,000 others: the home feed reads that many, so a limit here means it
/// never silently leaves anyone out.
pub async fn follow(follower: &User, followee: &User) -> laravel::Result<bool> {
    if follower.id == followee.id {
        return Ok(false);
    }
    if follower.following_count >= MAX_FOLLOWS && !is_following(follower.id, followee.id).await? {
        invalid!(follow => "You follow 2,000 fans, the most Koma allows. Unfollow someone to make room.");
    }

    let (follower_id, followee_id) = (follower.id, followee.id);

    db::transaction(async |_| {
        // The same lock blocking takes, so a block made at this moment is seen here, or sees this.
        lock_pair(follower_id, followee_id).await?;
        if blocks::between(follower_id, followee_id).await? {
            return Ok(false);
        }

        let inserted = db::query!(
            "INSERT INTO follows (follower_id, followee_id) VALUES ({follower_id}, {followee_id}) \
             ON CONFLICT DO NOTHING"
        )
        .insert()
        .await?;

        if inserted.rows_affected() == 1 {
            adjust_counts(follower_id, followee_id, 1).await?;
            // Track A: the fan followed hears about it (docs/14).
            notifications::notify(followee_id, follower, About::Follow).await?;
        }

        Ok(inserted.rows_affected() == 1)
    })
    .await
}

pub async fn unfollow(follower: &User, followee: &User) -> laravel::Result<bool> {
    let (follower_id, followee_id) = (follower.id, followee.id);

    db::transaction(async |_| {
        let deleted =
            db::query!("DELETE FROM follows WHERE follower_id = {follower_id} AND followee_id = {followee_id}")
                .delete()
                .await?;

        if deleted == 1 {
            adjust_counts(follower_id, followee_id, -1).await?;
        }

        Ok(deleted == 1)
    })
    .await
}

pub async fn is_following(follower_id: i64, followee_id: i64) -> laravel::Result<bool> {
    Ok(db::query!(
        "SELECT EXISTS (SELECT 1 FROM follows WHERE follower_id = {follower_id} AND followee_id = {followee_id})"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}

/// Ends any follow between two fans, both ways, with the counts. Blocking calls it inside its
/// own transaction, after `lock_pair`.
pub async fn sever(a: i64, b: i64) -> laravel::Result<()> {
    let followers = db::query!(
        "DELETE FROM follows WHERE (follower_id = {a} AND followee_id = {b}) OR (follower_id = {b} AND followee_id = {a}) \
         RETURNING follower_id"
    )
    .select_as::<i64>()
    .await?;
    for follower in followers {
        let followee = if follower == a { b } else { a };
        adjust_counts(follower, followee, -1).await?;
    }

    Ok(())
}

/// Locks both fans' rows in id order. A follows B while B follows A (or blocks A): the two
/// transactions can't each hold one row and wait for the other.
pub async fn lock_pair(a: i64, b: i64) -> laravel::Result<()> {
    db::query!("SELECT id FROM users WHERE id IN ({a}, {b}) ORDER BY id FOR NO KEY UPDATE")
        .select()
        .await?;

    Ok(())
}

async fn adjust_counts(follower_id: i64, followee_id: i64, by: i64) -> laravel::Result<()> {
    lock_pair(follower_id, followee_id).await?;
    db::query!("UPDATE users SET following_count = following_count + {by} WHERE id = {follower_id}")
        .update()
        .await?;
    db::query!("UPDATE users SET followers_count = followers_count + {by} WHERE id = {followee_id}")
        .update()
        .await?;

    Ok(())
}

/// One page of a person's followers or of the people they follow, newest first. Keyset
/// pagination: the cursor is the last row's follow time and id, so page 1,000 costs the same
/// as page 1.
pub async fn page(
    user_id: i64,
    direction: Direction,
    before: Option<&str>,
    size: i64,
) -> laravel::Result<(Vec<User>, Option<String>)> {
    let (at, id) = parse_cursor(before);
    let sql = match direction {
        Direction::Followers => {
            "SELECT follower_id, extract(epoch FROM created_at)::float8 FROM follows \
             WHERE followee_id = $1 AND (created_at, follower_id) < (to_timestamp($2) AT TIME ZONE 'UTC', $3) \
             ORDER BY created_at DESC, follower_id DESC LIMIT $4"
        }
        Direction::Following => {
            "SELECT followee_id, extract(epoch FROM created_at)::float8 FROM follows \
             WHERE follower_id = $1 AND (created_at, followee_id) < (to_timestamp($2) AT TIME ZONE 'UTC', $3) \
             ORDER BY created_at DESC, followee_id DESC LIMIT $4"
        }
    };

    let rows = db::default_connection_for::<db::sqlx::Postgres>()?
        .query(sql)
        .bind(user_id)
        .bind(at)
        .bind(id)
        .bind(size + 1)
        .select()
        .await?;

    let mut keys = Vec::with_capacity(rows.len());
    for row in &rows {
        keys.push((
            db::sqlx::Row::try_get::<i64, _>(row, 0)?,
            db::sqlx::Row::try_get::<f64, _>(row, 1)?,
        ));
    }

    let next = (keys.len() as i64 > size).then(|| {
        let (id, at) = keys[size as usize - 1];
        format!("{at}:{id}")
    });
    keys.truncate(size as usize);

    let ids: Vec<i64> = keys.iter().map(|(id, _)| *id).collect();
    let mut people = User::query().filter(User::id.is_in(ids.clone())).get().await?;
    people.sort_by_key(|person| ids.iter().position(|id| *id == person.id));

    Ok((people, next))
}

#[derive(Clone, Copy, Debug)]
pub enum Direction {
    Followers,
    Following,
}

/// A moment after every row, as Unix seconds (the year 5138), for the first page...
const FAR_FUTURE: f64 = 1e11;

fn parse_cursor(cursor: Option<&str>) -> (f64, i64) {
    cursor
        .and_then(|cursor| cursor.split_once(':'))
        .and_then(|(at, id)| Some((at.parse().ok()?, id.parse().ok()?)))
        .unwrap_or((FAR_FUTURE, i64::MAX))
}
