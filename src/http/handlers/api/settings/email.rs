use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::accounts::{self, ChangeEmail};
use crate::http::handlers::api::setup::Setup;
use crate::models::User;

/// `PUT /me/email`: needs the current password. The new address gets a code and the old one a
/// notice. Until the code comes back the account isn't set up, so this phone's token answers only
/// the setup endpoints: the app moves straight to `POST /me/verification`.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ChangeEmail>,
) -> laravel::Result<Json<serde_json::Value>> {
    accounts::change_email(&mut user, &form.email).await?;

    Ok(Json(json!({ "email": user.email, "setup": Setup::from(&user) })))
}
