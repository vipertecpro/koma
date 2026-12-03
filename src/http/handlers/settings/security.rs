use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::two_factor::{self, Starter};
use crate::actions::{browser_sessions, tokens};
use crate::models::User;

#[derive(Serialize)]
struct Setup {
    secret: String,
    qr_svg: String,
}

pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let setup = match two_factor::pending_secret(&user, Starter::Session(&session.id())).await? {
        Some(secret) => {
            let url = two_factor::setup_url(&secret, &user.email)?;
            Some(Setup {
                qr_svg: two_factor::qr_svg(&url)?,
                secret,
            })
        }
        None => None,
    };
    let recovery_codes: Option<Vec<String>> = session.get("two_factor.recovery_codes");

    Ok(inertia::render(
        "Settings/Security",
        props! {
            two_factor => user.has_two_factor(),
            setup,
            recovery_codes,
            sessions => browser_sessions::list(user.id, Some(&session.id())).await?,
            devices => tokens::devices(user.id, None).await?,
        },
    ))
}
