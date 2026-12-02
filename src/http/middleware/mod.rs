mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

/// The framework already sends X-Frame-Options and X-Content-Type-Options. These close the next
/// gaps; the full Content Security Policy arrives with the security milestone...
#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    next.run(request)
        .await
        .with_header("referrer-policy", "strict-origin-when-cross-origin")
        .with_header("permissions-policy", "camera=(self), microphone=(self), geolocation=()")
        .with_header("cross-origin-opener-policy", "same-origin")
}
