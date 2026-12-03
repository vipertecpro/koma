//! Joining, resetting a password and changing an email or password. The website and the API both
//! call these, with the same forms, so the rules live in one place: whatever the app may do, it
//! may do only on the website's terms.

use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::mail;
use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::actions::{tokens, verification};
use crate::mail::EmailChanged;
use crate::models::User;

/// Joining: a name, a handle, an email and a password.
#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required, max_length(60))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, regex(r"\A[a-z0-9_.]{3,30}\z"), unique(User::handle))]
    pub handle: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
    /// The phone's name, which the app sends so Settings can list it. The website leaves it out.
    #[validate(max_length(100))]
    pub device_name: Option<String>,
}

/// Creates the account and emails it a six-digit code. Nothing it can do counts until that code
/// comes back (`User::is_set_up`).
pub async fn register(form: &SignUp) -> laravel::Result<User> {
    let user = create!(User {
        name: form.name.trim(),
        handle: &form.handle,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    verification::send_code(&user).await?;

    Ok(user)
}

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
}

/// The one answer to a reset request, whether or not the email has an account.
pub const RESET_LINK_SENT: &str = "If that email has an account, we've sent it a reset link.";

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    pub token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

/// Resets the password with the emailed link's token. The framework signs every browser out;
/// whoever had the old password may also have signed a phone in with it, so every token goes too.
pub async fn reset_password(passwords: &Passwords<User>, form: &ResetPassword) -> laravel::Result<()> {
    let user = passwords.reset(&form.email, &form.token, &form.password).await?;
    tokens::revoke_all(user.id).await?;

    Ok(())
}

#[laravel::input]
#[validate(authenticated)]
pub struct ChangeEmail {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    pub email: String,
    #[validate(required, current_password)]
    pub password: Password,
}

/// A new address has to be verified again before it counts, so the account is no longer set up
/// until the code sent to it comes back. The old address is told, in case it wasn't its owner.
/// Returns false when the address didn't change.
pub async fn change_email(user: &mut User, email: &str) -> laravel::Result<bool> {
    if email == user.email {
        return Ok(false);
    }

    let old = user.clone();
    update!(user {
        email,
        email_verified_at: None::<Timestamp>
    })
    .await?;

    mail::to(&old)
        .send(EmailChanged {
            name: old.name.clone(),
            masked: mask(email),
        })
        .await?;
    verification::send_code(user).await?;

    Ok(true)
}

/// `haru@example.com` becomes `h•••@example.com`: enough for the owner to recognise, not enough
/// to hand an address to whoever reads the old inbox.
fn mask(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => {
            let first: String = local.chars().take(1).collect();
            format!("{first}•••@{domain}")
        }
        None => "•••".to_owned(),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct ChangePassword {
    #[validate(required, current_password)]
    pub current_password: Password,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

/// For actions that need the account's password again: two-step changes, recovery codes,
/// signing browsers out.
#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    pub password: Password,
}

/// Stores a new password from the app, which has no session to keep. A new hash fails every
/// browser's fingerprint check, so each one is signed out, and every phone's token is revoked;
/// the handler then issues the asking phone a fresh one. (The website calls
/// `Auth::update_password`, which keeps its own session.)
pub async fn store_password(user: &mut User, password: &Password) -> laravel::Result<()> {
    update!(user { password }).await?;
    tokens::revoke_all(user.id).await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::mask;

    #[test]
    fn a_masked_address_keeps_the_first_letter_and_the_domain() {
        assert_eq!(mask("haru@example.com"), "h•••@example.com");
        assert_eq!(mask("nonsense"), "•••");
    }
}
