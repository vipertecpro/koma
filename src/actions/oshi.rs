//! A fan's 推し (oshi): the one character they hold dearest. A fan has one at a time, and the
//! character's count of fans changes in the same transaction, so it's always exact.

use laravel::db;

use crate::models::{Character, User};

/// Makes `character` the fan's oshi, in place of any other.
pub async fn choose(user: &User, character: &Character) -> laravel::Result<()> {
    let (user_id, character_id) = (user.id, character.id);

    db::transaction(async |_| {
        let previous = db::query!("SELECT oshi_id FROM users WHERE id = {user_id} FOR UPDATE")
            .scalar::<Option<i64>>()
            .await?
            .flatten();
        if previous == Some(character_id) {
            return Ok(());
        }
        // Two fans swapping 推し (one X to Y, the other Y to X) would otherwise lock the two
        // characters in opposite orders and deadlock. Locking both in id order first can't.
        let ids: Vec<i64> = previous.into_iter().chain([character_id]).collect();
        db::query!("SELECT id FROM characters WHERE id IN ({...ids}) ORDER BY id FOR NO KEY UPDATE")
            .select()
            .await?;

        db::query!("UPDATE users SET oshi_id = {character_id}, oshi_since = now() WHERE id = {user_id}")
            .update()
            .await?;
        db::query!("UPDATE characters SET oshi_count = oshi_count + 1 WHERE id = {character_id}")
            .update()
            .await?;
        if let Some(previous) = previous {
            db::query!("UPDATE characters SET oshi_count = oshi_count - 1 WHERE id = {previous}")
                .update()
                .await?;
        }

        Ok(())
    })
    .await
}

/// Lets the fan's oshi go. Nothing happens when they have none.
pub async fn release(user: &User) -> laravel::Result<()> {
    let user_id = user.id;

    db::transaction(async |_| {
        let previous = db::query!("SELECT oshi_id FROM users WHERE id = {user_id} FOR UPDATE")
            .scalar::<Option<i64>>()
            .await?
            .flatten();
        let Some(previous) = previous else {
            return Ok(());
        };

        db::query!("UPDATE users SET oshi_id = NULL, oshi_since = NULL WHERE id = {user_id}")
            .update()
            .await?;
        db::query!("UPDATE characters SET oshi_count = oshi_count - 1 WHERE id = {previous}")
            .update()
            .await?;

        Ok(())
    })
    .await
}

/// The fan's oshi, if they have one.
pub async fn of(user: &User) -> laravel::Result<Option<Character>> {
    match user.oshi_id {
        Some(id) => Character::query().filter(Character::id.eq(id)).first().await,
        None => Ok(None),
    }
}
