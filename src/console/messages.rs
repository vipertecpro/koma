use laravel::console::{Console, command};

use crate::actions::{conversation_desk, messages};

/// Deletes messages whose disappearing timer has run out. Runs every minute; pages already hide
/// expired messages, so this only has to keep the database from holding them.
#[command("koma:sweep-messages")]
pub async fn sweep_messages(console: &mut Console) -> laravel::Result<()> {
    let deleted = messages::sweep().await?;
    console.success(format!("Deleted {deleted} disappeared messages."));

    Ok(())
}

/// Re-encrypts message bodies and group names that are still under a key listed in
/// `APP_PREVIOUS_KEYS`. Run it after rotating `APP_KEY`, then retire the old key.
#[command("koma:reencrypt-messages")]
pub async fn reencrypt_messages(console: &mut Console) -> laravel::Result<()> {
    let done = conversation_desk::reencrypt().await?;
    console.success(format!("Re-encrypted {done} messages and group names."));

    Ok(())
}
