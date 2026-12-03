use laravel::auth::Authenticated;
use laravel::broadcast::Channels;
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

/// The same channels, as a handler for the app's token-guarded route.
pub fn for_api() -> Channels {
    let mut channels = Channels::default();
    routes(&mut channels);
    channels
}

/// A fan's own channel: new messages, requests and unread counts, for them alone.
async fn own_channel(Params(user): Params<i64>, Authenticated(me): Authenticated<User>) -> bool {
    me.id == user
}
