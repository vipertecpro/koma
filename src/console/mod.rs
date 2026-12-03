mod catalogue;
// Track A: 推し birthday notifications.
mod oshi_birthdays;
mod prune_pictures;
mod recount;
mod seed;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("koma:prune-pictures").weekly();
    // Track A: hourly, so a birthday arrives soon after midnight in Japan whatever the server's zone.
    schedule.command("koma:oshi-birthdays").hourly();
}
