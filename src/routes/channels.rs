use laravel::auth::Authenticated;
use laravel::broadcast::Channels;
use laravel::config::broadcasting::ConnectionConfig;
use laravel::prelude::*;

use crate::models::User;

/// Who may listen on which private channel. The website asks at `POST /broadcasting/auth` (with
/// its session) and the app at `POST /api/v1/broadcasting/auth` (with its token); both run these
/// same checks. Channels carry signals, never message bodies: see docs/22-realtime.md.
pub fn routes(channel: &mut Channels) {
    // track D: realtime
    // Grants are always signed with the `reverb` connection's credentials, the Pusher-protocol
    // app key and secret, so publishing can go to the log while a developer works without
    // breaking subscriptions, and so tests can check grants without a server.
    channel.via("reverb");
    channel.private("users.{user}", own_channel);
}

/// The channels as a route handler, for the website's session route and the app's token route.
/// Both are registered by hand rather than with `routing.channels`, so each carries its own
/// throttle and the `signable` guard.
pub fn grants() -> Channels {
    let mut channels = Channels::default();
    routes(&mut channels);
    channels
}

/// Whether grants can be signed: the `reverb` connection has its app id, key and secret.
/// Production has none until the owner picks a realtime service, and the framework then fails
/// inside the handler with a `500`; the routes refuse first instead (`middleware::realtime_grants`).
pub fn signable() -> bool {
    matches!(
        laravel::config().broadcasting.connections.get("reverb"),
        Some(ConnectionConfig::Reverb(reverb))
            if !reverb.app_id.is_empty() && !reverb.key.is_empty() && !reverb.secret.is_empty()
    )
}

/// A fan's own channel: new messages, requests and unread counts, for them alone.
async fn own_channel(Params(user): Params<i64>, Authenticated(me): Authenticated<User>) -> bool {
    me.id == user
}
