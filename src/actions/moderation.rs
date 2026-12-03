//! Suspending and banning, shared by The Desk's person page and the Proof desk so both do exactly
//! the same thing. Callers run these inside the transaction that records the decision and the
//! audit entry, and move pictures (which a transaction can't undo) afterwards.

use laravel::db;

use crate::actions::tokens;

/// Suspends a fan for `days` days from now, replacing any shorter or longer suspension, and signs
/// them out on every browser and phone so it takes effect on their next request.
pub async fn suspend(user_id: i64, days: i64, reason: &str) -> laravel::Result<()> {
    let days = days.clamp(1, 365) as i32;
    db::query!(
        // UTC without a zone, as `User::standing` reads it against the app's clock.
        "UPDATE users SET suspended_until = (now() AT TIME ZONE 'UTC') + make_interval(days => {days}), moderation_note = {reason}, \
         updated_at = now() WHERE id = {user_id}"
    )
    .update()
    .await?;

    sign_out_everywhere(user_id).await
}

pub async fn lift_suspension(user_id: i64) -> laravel::Result<()> {
    db::query!("UPDATE users SET suspended_until = NULL, updated_at = now() WHERE id = {user_id}")
        .update()
        .await?;

    Ok(())
}

/// Bans a fan until staff lift it, and signs them out everywhere. An earlier ban keeps its date.
pub async fn ban(user_id: i64, reason: &str) -> laravel::Result<()> {
    db::query!(
        "UPDATE users SET banned_at = coalesce(banned_at, now()), moderation_note = {reason}, updated_at = now() \
         WHERE id = {user_id}"
    )
    .update()
    .await?;

    sign_out_everywhere(user_id).await
}

pub async fn lift_ban(user_id: i64) -> laravel::Result<()> {
    db::query!("UPDATE users SET banned_at = NULL, updated_at = now() WHERE id = {user_id}")
        .update()
        .await?;

    Ok(())
}

async fn sign_out_everywhere(user_id: i64) -> laravel::Result<()> {
    db::query!("DELETE FROM sessions WHERE user_id = {user_id}")
        .delete()
        .await?;

    tokens::revoke_all(user_id).await
}
