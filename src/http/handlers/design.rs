use laravel::inertia::{self, Page, props};

pub async fn show() -> Page {
    inertia::render("Design", props! { version => env!("CARGO_PKG_VERSION") })
}
