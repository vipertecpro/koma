pub mod interests;
pub mod profile;

use laravel::validation::invalid;

use crate::models::User;

/// The welcome steps come after the email is verified. The website lets an unverified account
/// reach `/welcome`; the API doesn't, so a setup token can't upload a picture for an address
/// nobody has proved.
fn refuse_if_unverified(user: &User) -> laravel::Result<()> {
    if user.email_verified_at.is_none() {
        invalid!(code => "Verify your email first: enter the code we sent you.");
    }

    Ok(())
}
