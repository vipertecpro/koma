use laravel::db;
use laravel::prelude::*;
use serde_json::Value;

use crate::models::User;

/// Writes one entry to the append-only audit log for a staff action on `subject`.
pub async fn record(
    actor: &User,
    action: &str,
    subject: (&str, i64),
    details: Value,
    request: Option<&Request>,
) -> laravel::Result<()> {
    let (subject_type, subject_id) = subject;
    let ip = request.map(|request| request.ip().to_string());
    let agent = request
        .and_then(|request| request.header("user-agent"))
        .map(|agent| agent.chars().take(300).collect::<String>());
    let actor_id = actor.id;

    db::query!(
        "INSERT INTO audit_logs (actor_id, action, subject_type, subject_id, details, ip_address, user_agent) \
         VALUES ({actor_id}, {action}, {subject_type}, {subject_id}, {details}, {ip}, {agent})"
    )
    .statement()
    .await?;

    Ok(())
}
