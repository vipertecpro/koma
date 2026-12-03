use laravel::console::{Console, command};

use crate::actions::{birthdays, notifications};

/// Tells fans when their 推し has a birthday today, in Japan. Runs every hour, so the news arrives
/// soon after midnight Tokyo time; running it again tells nobody twice.
#[command("koma:oshi-birthdays")]
pub async fn oshi_birthdays(console: &mut Console) -> laravel::Result<()> {
    let told = notifications::oshi_birthdays(birthdays::today()?).await?;
    console.info(format!("{told} fans told about their 推し's birthday."));

    Ok(())
}
