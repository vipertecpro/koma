//! Whether to show remote artwork. Posters and character art come from third-party CDNs and no
//! source licenses them, so they are only ever linked, never copied, and one switch turns them
//! off everywhere: set KOMA_REMOTE_ART=false and every page falls back to drawn posters and
//! lettered portraits.

use std::sync::OnceLock;

pub fn remote() -> bool {
    static REMOTE: OnceLock<bool> = OnceLock::new();
    *REMOTE.get_or_init(|| {
        !matches!(
            std::env::var("KOMA_REMOTE_ART")
                .as_deref()
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Ok("false" | "0" | "off" | "no")
        )
    })
}

/// The URL when remote artwork is on.
pub fn url(url: &Option<String>) -> Option<String> {
    remote().then(|| url.clone()).flatten()
}
