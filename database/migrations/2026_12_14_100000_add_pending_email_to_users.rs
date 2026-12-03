use laravel::db::AnyTransaction;

/// A new email address waits here until the code sent to it comes back, and only then replaces
/// `email`. Until then the account keeps its verified address, which is where password resets go.
/// Not unique: two accounts may both ask for an address; the swap checks it's still free.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("ALTER TABLE users ADD COLUMN pending_email text")
        .statement()
        .await?;

    Ok(())
}
