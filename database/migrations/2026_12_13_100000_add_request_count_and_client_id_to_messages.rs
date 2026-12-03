use laravel::db::AnyTransaction;

/// Two columns the first review asked for. See docs/23-messages.md.
///
/// - `conversation_members.waiting_sent` counts the messages someone sent while the person they
///   wrote to hadn't accepted. The three-message cap reads it rather than counting live rows, so
///   a disappearing timer can't reset the cap when the sweep deletes those messages.
/// - `messages.client_id` lets a client that lost the answer to a send try again safely: a repeat
///   with the same id returns the message already stored instead of storing it twice.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        "ALTER TABLE conversation_members ADD COLUMN waiting_sent smallint NOT NULL DEFAULT 0",
        "ALTER TABLE messages ADD COLUMN client_id varchar(64)",
        "CREATE UNIQUE INDEX messages_client_id_unique ON messages (conversation_id, user_id, client_id) \
         WHERE client_id IS NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
