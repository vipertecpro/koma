mod catalogue;
// track D: messages
mod messages;
mod prune_pictures;
mod recount;
mod seed;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("koma:prune-pictures").weekly();
    // track D: messages
    schedule.command("koma:sweep-messages").every_minute();
}
