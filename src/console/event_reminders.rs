use laravel::console::{Console, command};

use crate::actions::notifications;

/// Track C: tells fans on the website that an event they answered starts within a day, then
/// within the hour, as the app does on the phone. Runs every five minutes; running it again tells
/// nobody twice.
#[command("koma:event-reminders")]
pub async fn event_reminders(console: &mut Console) -> laravel::Result<()> {
    let told = notifications::event_reminders(laravel::now().timestamp()).await?;
    console.info(format!("{told} event reminders sent."));

    Ok(())
}
