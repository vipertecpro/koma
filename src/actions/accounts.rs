//! Joining, resetting a password and changing an email or password. The website and the API both
//! call these, with the same forms, so the rules live in one place: whatever the app may do, it
//! may do only on the website's terms.
//!
//! None of these answers says whether an address has an account. Joining with a taken address
//! looks the same as joining with a free one (the address's owner is emailed instead), and a
//! reset request gets the same sentence either way.

use laravel::auth::Passwords;
use laravel::db;
use laravel::hash::{self, Password};
use laravel::mail::{self, Address};
use laravel::model::{create, update};

use crate::actions::tokens;
use crate::actions::verification::{self, Verified};
use crate::mail::{AddressInUse, EmailChanged};
use crate::models::User;

/// Joining: a name, a handle, an email and a password. Handles are public, so a taken one is
/// said so; whether an email is taken is never said.
#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required, max_length(60))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, regex(r"\A[a-z0-9_.]{3,30}\z"), unique(User::handle))]
    pub handle: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

/// The one answer to joining, whether or not the email was free.
pub const CODE_SENT: &str = "Check your email for a six-digit code. It works for 15 minutes.";

/// Creates the account and emails it a six-digit code, or, when the address already has an
/// account, tells that account's owner instead. Either way the password is hashed and one email
/// goes out, so both take about as long. A failing mail provider doesn't fail the join: the code
/// can be sent again.
pub async fn join(form: &SignUp) -> laravel::Result<()> {
    match User::first_where(User::email.eq(&form.email)).await? {
        Some(owner) => {
            hash::make(&form.password).await?;
            let sent = mail::to(&owner)
                .send(AddressInUse {
                    name: owner.name.clone(),
                })
                .await;
            if let Err(error) = sent {
                tracing::error!(%error, "the address-in-use notice couldn't be sent");
            }
        }
        None => {
            let user = create!(User {
                name: form.name.trim(),
                handle: &form.handle,
                email: &form.email,
                password: &form.password,
            })
            .await?;

            if let Err(error) = verification::send_code(&user).await {
                tracing::error!(%error, "the verification code couldn't be sent");
            }
        }
    }

    Ok(())
}

/// The code that finishes joining, sent with the address it went to. Returns the account when
/// the code is right; a wrong code, an unknown address and an account that's already verified
/// all come back as None, with the same answer.
#[laravel::input]
#[validate(anyone)]
pub struct JoinCode {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, min_length(6), max_length(12))]
    pub code: String,
    /// The phone's name, which the app sends so Settings can list it. The website leaves it out.
    #[validate(max_length(100))]
    pub device_name: Option<String>,
}

pub async fn finish_joining(email: &str, code: &str) -> laravel::Result<Option<User>> {
    let Some(mut user) = User::first_where(User::email.eq(email)).await? else {
        return Ok(None);
    };
    if user.email_verified_at.is_some() {
        return Ok(None);
    }

    Ok(match verification::confirm(&mut user, code).await? {
        Verified::Done => Some(user),
        Verified::Wrong | Verified::Taken => None,
    })
}

/// Asking for a new code while joining. Sends one only to an account that is still unverified,
/// and says the same thing either way.
#[laravel::input]
#[validate(anyone)]
pub struct JoinEmail {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
}

pub async fn resend_joining_code(email: &str) -> laravel::Result<()> {
    if let Some(user) = User::first_where(User::email.eq(email)).await?
        && user.email_verified_at.is_none()
        && let Err(error) = verification::send_code(&user).await
    {
        tracing::error!(%error, "the verification code couldn't be sent");
    }

    Ok(())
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
/// The link went to the account's address, so following it proves that address: an account
/// someone else started with it and never verified now belongs to whoever reads that inbox.
pub async fn reset_password(passwords: &Passwords<User>, form: &ResetPassword) -> laravel::Result<()> {
    let user = passwords.reset(&form.email, &form.token, &form.password).await?;
    tokens::revoke_all(user.id).await?;

    let (id, email) = (user.id, user.email.clone());
    db::query!(
        "UPDATE users SET email_verified_at = now() \
         WHERE id = {id} AND email = {email} AND email_verified_at IS NULL"
    )
    .update()
    .await?;

    Ok(())
}

#[laravel::input]
#[validate(authenticated)]
pub struct ChangeEmail {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, current_password)]
    pub password: Password,
}

/// Asks to move the account to a new address. The account stays on its verified address, which
/// is where resets go, until the code sent to the new one comes back (`verification::confirm`
/// swaps them in one statement). The current address is told; when the new one already has an
/// account, its owner is told instead of being sent a code, and the answer here is the same.
/// Asking for the current address again cancels a waiting change. Returns false when nothing new
/// was asked for. The handlers then sign out every other browser and phone.
pub async fn change_email(user: &mut User, email: &str) -> laravel::Result<bool> {
    if email == user.email {
        if user.pending_email.is_some() {
            update!(user {
                pending_email: None::<String>
            })
            .await?;
            verification::forget(user).await?;
        }

        return Ok(false);
    }

    update!(user {
        pending_email: Some(email)
    })
    .await?;

    mail::to(&*user)
        .send(EmailChanged {
            name: user.name.clone(),
            masked: mask(email),
        })
        .await?;

    match User::first_where(User::email.eq(email)).await? {
        Some(owner) => {
            mail::to(Address::new(email).with_name(&owner.name))
                .send(AddressInUse { name: owner.name })
                .await?;
        }
        None => verification::send_code(user).await?,
    }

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
