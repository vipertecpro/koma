mod catalogue;
mod prune_pictures;
mod recount;
mod seed;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("koma:prune-pictures").weekly();
}
