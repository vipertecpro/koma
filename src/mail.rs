use laravel::mail::Mailable;

/// The six-digit code that proves someone owns the email address they signed up with.
#[derive(Mailable)]
#[mail(subject = "{code} is your Koma code", view = "mail.verification-code")]
pub struct VerificationCode {
    pub name: String,
    pub code: String,
    pub minutes: u32,
}
