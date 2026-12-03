use laravel::prelude::*;
use serde_json::json;

use crate::actions::accounts::{self, SignUp};
use crate::actions::tokens;
use crate::http::handlers::api::setup::Setup;
use crate::http::resources::Me;

/// Joins from the app: the website's form and rules, plus the phone's name. The account gets a
/// `setup` token, which opens only the verify and welcome endpoints until the emailed code comes
/// back and the interests are chosen.
pub async fn store(Valid(form): Valid<SignUp>) -> laravel::Result<Response> {
    let user = accounts::register(&form).await?;
    let device = form.device_name.as_deref().unwrap_or("Koma app");
    let token = tokens::issue(&user, device).await?;

    Ok(Json(json!({
        "token": token,
        "user": Me::new(&user, false),
        "setup": Setup::from(&user),
    }))
    .with_status(StatusCode::CREATED)
    .into_response())
}
