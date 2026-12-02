use laravel::inertia::{self, Page, props};

/// Theme and motion preferences live in the browser, so this page only renders.
pub async fn show() -> Page {
    inertia::render("settings/Appearance", props! {})
}
