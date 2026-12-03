use laravel::config::Section;
use serde::Serialize;

/// Where browsers and the app open their realtime connection. Koma publishes through the
/// framework's `reverb` broadcast connection (`REVERB_HOST`, `REVERB_PORT`, `REVERB_SCHEME`), but
/// clients may need another address: a proxy's public name in front of a Reverb that listens on
/// loopback, or a hosted Pusher-compatible service, which takes events on one host
/// (`api-<cluster>.pusher.com`) and sockets on another (`ws-<cluster>.pusher.com`). Each
/// `REALTIME_*` variable falls back to its `REVERB_*` twin, so a local setup needs neither.
#[derive(Debug, Clone, Section)]
pub struct Realtime {
    #[env("BROADCAST_CONNECTION", default = "discard")]
    pub connection: String,
    #[env("REVERB_APP_KEY")]
    pub key: Option<String>,
    #[env("REVERB_HOST", default = "localhost")]
    pub reverb_host: String,
    #[env("REVERB_PORT", default = 8080)]
    pub reverb_port: u16,
    #[env("REVERB_SCHEME", default = "http")]
    pub reverb_scheme: String,
    #[env("REALTIME_HOST")]
    pub host: Option<String>,
    #[env("REALTIME_PORT")]
    pub port: Option<u16>,
    #[env("REALTIME_SCHEME")]
    pub scheme: Option<String>,
    /// A path prefix in front of `/app/{key}`, for a proxy that forwards a subpath to Reverb.
    #[env("REALTIME_PATH")]
    pub path: Option<String>,
}

/// What a client needs to connect: never the secret, which stays on the server.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ClientConfig {
    pub key: String,
    pub host: String,
    pub port: u16,
    pub scheme: String,
    pub path: String,
}

impl Realtime {
    /// The client's settings, or nothing while broadcasts go to the log or nowhere: then pages
    /// don't try to connect, and fall back to fetching when they come back into view.
    pub fn client(&self) -> Option<ClientConfig> {
        let key = self.key.clone().filter(|key| !key.is_empty())?;
        if self.connection != "reverb" {
            return None;
        }
        let scheme = self.scheme.clone().unwrap_or_else(|| self.reverb_scheme.clone());

        Some(ClientConfig {
            key,
            host: self.host.clone().unwrap_or_else(|| self.reverb_host.clone()),
            port: self.port.unwrap_or(self.reverb_port),
            scheme: if scheme == "https" { "https" } else { "http" }.to_owned(),
            path: self.path.clone().unwrap_or_default().trim_end_matches('/').to_owned(),
        })
    }
}

impl ClientConfig {
    /// The socket's origin, which the Content Security Policy must allow.
    pub fn origin(&self) -> String {
        let scheme = if self.scheme == "https" { "wss" } else { "ws" };

        format!("{scheme}://{}:{}", self.host, self.port)
    }
}

/// The page's client settings, read from the loaded configuration.
pub fn client() -> Option<ClientConfig> {
    laravel::config().section::<Realtime>().client()
}
