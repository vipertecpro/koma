use laravel::validation::invalid;

use crate::models::{Standing, User};

/// Banned and suspended people can't sign in; the message says which, and until when.
pub fn refuse_if_blocked(user: &User) -> laravel::Result<()> {
    match user.standing() {
        Standing::Active => Ok(()),
        Standing::Banned => invalid!(email => "This account has been banned for breaking the community guidelines."),
        Standing::Suspended => {
            let until = user
                .suspended_until
                .map(|until| until.strftime("%-d %B %Y").to_string())
                .unwrap_or_default();

            invalid!(email => format!("This account is suspended until {until}."))
        }
    }
}
