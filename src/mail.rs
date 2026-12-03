use laravel::mail::Mailable;

/// The six-digit code that proves someone owns the email address they signed up with.
#[derive(Mailable)]
#[mail(subject = "{code} is your Koma code", view = "mail.verification-code")]
pub struct VerificationCode {
    pub name: String,
    pub code: String,
    pub minutes: u32,
}

/// Tells the account's address that someone asked to move the account to another one, in case its
/// owner didn't. The account stays on this address until the new one's code comes back.
#[derive(Mailable)]
#[mail(
    subject = "Someone asked to change your Koma email address",
    view = "mail.email-changed"
)]
pub struct EmailChanged {
    pub name: String,
    /// The new address, partly hidden.
    pub masked: String,
}

// track F: API parity
/// Sent instead of a code when someone joins, or moves an account, to an address that already has
/// an account. Whoever asked sees the same answer either way, so joining can't be used to learn
/// which addresses are on Koma; the address's owner learns someone tried.
#[derive(Mailable)]
#[mail(subject = "Someone tried to use your email on Koma", view = "mail.address-in-use")]
pub struct AddressInUse {
    pub name: String,
}
