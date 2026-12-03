use laravel::mail::Mailable;

/// The six-digit code that proves someone owns the email address they signed up with.
#[derive(Mailable)]
#[mail(subject = "{code} is your Koma code", view = "mail.verification-code")]
pub struct VerificationCode {
    pub name: String,
    pub code: String,
    pub minutes: u32,
}

/// Tells the old address that the account's email changed, in case its owner didn't change it.
#[derive(Mailable)]
#[mail(subject = "Your Koma email address changed", view = "mail.email-changed")]
pub struct EmailChanged {
    pub name: String,
    /// The new address, partly hidden.
    pub masked: String,
}
