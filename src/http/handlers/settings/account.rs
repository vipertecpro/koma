use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::models::User;

pub async fn edit(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render("Settings/Account", props! { email => user.email.clone() })
}
