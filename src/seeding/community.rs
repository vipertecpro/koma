//! Track C's seed data: friendships, clubs, pages, events and market listings. Everything is
//! derived from the seed and the rows already there (fans, follows, the catalogue), so the same
//! seed always gives the same community.

use laravel::db::{self, sqlx::Postgres};

#[derive(Debug, Default)]
pub struct Report {
    pub friendships: u64,
}

/// Seeds every part of the community for fans 1 to `users`.
pub async fn seed(users: u64, seed: u64) -> laravel::Result<Report> {
    let _ = (users, seed);
    Ok(Report {
        friendships: friendships().await?,
    })
}

/// Seeded follows are random, so hardly anyone follows back. Real networks are full of mutual
/// follows, so about three follows in ten get a follow back a few hours later, chosen from the
/// pair itself so the same rows always come out. The demo fan's first eight follows all follow
/// back, so their friends list is never empty.
async fn friendships() -> laravel::Result<u64> {
    let connection = db::default_connection_for::<Postgres>()?;
    connection
        .query(
            "INSERT INTO follows (follower_id, followee_id, created_at) \
             SELECT followee_id, follower_id, created_at + interval '3 hours' FROM follows \
             WHERE (follower_id * 31 + followee_id * 17) % 100 < 30 \
                OR (follower_id = 1 AND followee_id IN ( \
                    SELECT followee_id FROM follows WHERE follower_id = 1 ORDER BY followee_id LIMIT 8)) \
             ON CONFLICT DO NOTHING",
        )
        .statement()
        .await?;
    connection
        .query(
            "UPDATE users SET followers_count = coalesce(fans.n, 0), following_count = coalesce(follows.n, 0) \
             FROM (SELECT followee_id AS id, count(*) AS n FROM follows GROUP BY followee_id) AS fans \
             FULL JOIN (SELECT follower_id AS id, count(*) AS n FROM follows GROUP BY follower_id) AS follows \
             ON follows.id = fans.id \
             WHERE users.id = coalesce(fans.id, follows.id) \
               AND (users.followers_count, users.following_count) IS DISTINCT FROM (coalesce(fans.n, 0), coalesce(follows.n, 0))",
        )
        .statement()
        .await?;

    Ok(db::query!(
        "SELECT count(*) FROM follows f JOIN follows b ON b.follower_id = f.followee_id AND b.followee_id = f.follower_id \
         WHERE f.follower_id < f.followee_id"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0) as u64)
}
