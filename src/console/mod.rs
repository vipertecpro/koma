mod catalogue;
// track D: messages
mod messages;
// Track A: 推し birthday notifications.
mod oshi_birthdays;
mod prune_pictures;
mod recount;
mod seed;
// Track C (community)
mod event_reminders;
mod seed_community;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("koma:prune-pictures").weekly();
    // track D: messages
    schedule.command("koma:sweep-messages").every_minute();
    // Track A: hourly, so a birthday arrives soon after midnight in Japan whatever the server's zone.
    schedule.command("koma:oshi-birthdays").hourly();
    // Track C: web reminders a day and an hour before an event, so five minutes is close enough.
    schedule.command("koma:event-reminders").every_five_minutes();
}
