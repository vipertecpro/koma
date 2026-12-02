use laravel::auth::Authenticated;
use laravel::hash::Password;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::actions::verification;
use crate::http::handlers::auth::email_verification;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ChangeEmail {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    email: String,
    #[validate(required, current_password)]
    password: Password,
}

/// A new address has to be verified again before it counts.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ChangeEmail>,
) -> laravel::Result<Redirect> {
    if form.email == user.email {
        return Ok(Redirect::back());
    }

    update!(user {
        email: &form.email,
        email_verified_at: None::<Timestamp>
    })
    .await?;
    verification::send_code(&user).await?;

    Ok(redirect!(email_verification::show))
}
