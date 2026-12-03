use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::accounts::{self, CODE_SENT, JoinCode, JoinEmail, SignUp};
use crate::actions::sign_in::refuse_if_blocked;
use crate::actions::tokens;
use crate::http::handlers::api::setup::Setup;
use crate::http::resources::Me;

/// `POST /accounts`: joins from the app, with the website's form and rules. The answer is the
/// same whether the email was free or already has an account, and it carries no token: the
/// account gets one only once the emailed code comes back.
pub async fn store(Valid(form): Valid<SignUp>) -> laravel::Result<Response> {
    accounts::join(&form).await?;

    Ok(code_sent())
}

/// `POST /accounts/verification`: the emailed code, with the address it went to. A right code
/// verifies the account and returns its first token, a `setup` one until the welcome steps are
/// done. A wrong code, an unknown address and an already-verified account get the same `422`.
pub async fn verify(Valid(form): Valid<JoinCode>) -> laravel::Result<Response> {
    let Some(user) = accounts::finish_joining(&form.email, &form.code).await? else {
        invalid!(code => "That code is wrong or has expired. Send a new one and try again.");
    };
    refuse_if_blocked(&user)?;

    let device = form.device_name.as_deref().unwrap_or("Koma app");
    let token = tokens::issue(&user, device).await?;

    Ok(Json(json!({
        "token": token,
        "user": Me::new(&user, false),
        "setup": Setup::from(&user),
    }))
    .into_response())
}

/// `POST /accounts/verification/resend`: a new code for an account still joining. Same answer
/// whether or not the address has one.
pub async fn resend(Valid(form): Valid<JoinEmail>) -> laravel::Result<Response> {
    accounts::resend_joining_code(&form.email).await?;

    Ok(code_sent())
}

fn code_sent() -> Response {
    Json(json!({ "message": CODE_SENT }))
        .with_status(StatusCode::ACCEPTED)
        .into_response()
}
