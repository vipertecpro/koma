pub mod bonds;
pub mod bulk;
pub mod catalogue;
pub mod fans;
mod names;
pub mod posts;

use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

/// `db:seed`: the single demo account. For thousands or millions of fans, use `koma:seed`.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    create!(User::factory() {
        name: "Koma Demo",
        handle: fans::DEMO_HANDLE,
        email: fans::DEMO_EMAIL,
    })
    .await?;

    Ok(())
}
