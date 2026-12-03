use laravel::auth::Authenticate;
use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::api::realtime;
use crate::http::handlers::api::{
    birthday_wishes, characters, comment_replies, comments, discover, episode_posts, fan_cards, followers, following,
    follows, health, me, meta, oshi, place_stamps, post_comments, posts, profiles, series, tokens, upcoming,
    user_posts, watched_episodes, watchlist_entries,
};
use crate::http::middleware::realtime_grants;
// track F: API parity
use crate::http::handlers::api::{
    accounts, email_verification, onboarding, password_reset_links, password_resets, settings, setup, user_cards,
    verification_codes, watchlists,
};
// Track B (safety).
use crate::http::handlers::api::{blocks, decisions, mutes, reports};
// Track C (community)
use crate::http::handlers::api::{friend_suggestions, friends};
use crate::routes::{channels, community, messages, throttles};
use crate::services::api_tokens::{ApiTokens, SetupTokens};

pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(|route| {
        route.get("/meta", meta::show);
        route.get("/health", health::show);
        route
            .post("/tokens", tokens::store)
            .middleware(Throttle::per_minute(10).bucket("api-tokens"));

        // track F: API parity. Joining and resetting a password need no token. The setup group
        // takes any live token, `setup` included, and holds only what an account needs before
        // it's set up; everything else stays behind the full-token group below.
        route.post("/accounts", accounts::store).middleware(throttles::join());
        route
            .post("/accounts/verification", accounts::verify)
            .middleware(throttles::verify());
        route
            .post("/accounts/verification/resend", accounts::resend)
            .middleware(throttles::verify_resend());
        route
            .post("/password-reset-links", password_reset_links::store)
            .middleware(throttles::forgot());
        route
            .post("/password-resets", password_resets::store)
            .middleware(throttles::password_resets());
        route
            .middleware(Authenticate::via::<SetupTokens>())
            .middleware(throttles::api())
            .group(|route| {
                route.get("/me/setup", setup::show);
                // Any live token may sign its own phone out, a `setup` one included.
                route.delete("/tokens/current", tokens::destroy);
                route
                    .post("/me/verification", email_verification::store)
                    .middleware(throttles::verify());
                route
                    .post("/me/verification/resend", verification_codes::store)
                    .middleware(throttles::verify_resend());
                route
                    .post("/me/onboarding/profile", onboarding::profile::store)
                    .middleware(throttles::profile_changes())
                    .middleware(LimitUploads::megabytes(20));
                route
                    .put("/me/onboarding/interests", onboarding::interests::update)
                    .middleware(throttles::profile_changes());
            });

        // The throttle comes after the guard, so it counts per fan rather than per address.
        route
            .middleware(Authenticate::via::<ApiTokens>())
            .middleware(throttles::api())
            .group(|route| {
                // track D: realtime
                route
                    .post("/broadcasting/auth", channels::grants())
                    .middleware(throttles::channel_grants())
                    .middleware(realtime_grants);
                route.get("/realtime", realtime::show);
                messages::api(route);

                route.get("/me", me::show);
                route.get("/me/card", fan_cards::show);
                route.get("/me/upcoming", upcoming::index);
                route.get("/users/{user:handle}", profiles::show);
                route
                    .post("/users/{user:handle}/follow", follows::store)
                    .middleware(throttles::follows());
                route
                    .delete("/users/{user:handle}/follow", follows::destroy)
                    .middleware(throttles::follows());
                // Track B (safety): blocking and muting.
                route.get("/me/blocks", blocks::index);
                route.get("/me/mutes", mutes::index);
                route
                    .post("/users/{user:handle}/block", blocks::store)
                    .middleware(throttles::blocks());
                route
                    .delete("/users/{user:handle}/block", blocks::destroy)
                    .middleware(throttles::blocks());
                route
                    .post("/users/{user:handle}/mute", mutes::store)
                    .middleware(throttles::blocks());
                route
                    .delete("/users/{user:handle}/mute", mutes::destroy)
                    .middleware(throttles::blocks());
                route.get("/reports/reasons", reports::reasons);
                route.get("/me/reports", reports::index);
                route.post("/reports", reports::store).middleware(throttles::reports());
                route.get("/me/decisions", decisions::index);
                // End of track B.
                route.get("/users/{user:handle}/followers", followers::index);
                route.get("/users/{user:handle}/following", following::index);
                route.get("/users/{user:handle}/posts", user_posts::index);
                route
                    .post("/posts", posts::store)
                    .middleware(throttles::posts())
                    .middleware(LimitUploads::megabytes(45));
                route.get("/posts/{post}", posts::show);
                route
                    .delete("/posts/{post}", posts::destroy)
                    .middleware(throttles::deletions());
                route.get("/posts/{post}/comments", post_comments::index);
                route
                    .post("/posts/{post}/comments", post_comments::store)
                    .middleware(throttles::comments());
                route.get("/comments/{comment}/replies", comment_replies::index);
                route
                    .post("/comments/{comment}/replies", comment_replies::store)
                    .middleware(throttles::comments());
                route
                    .delete("/comments/{comment}", comments::destroy)
                    .middleware(throttles::deletions());
                route.get("/series/{series:slug}/episodes/{number}/posts", episode_posts::index);
                route.get("/discover", discover::show);
                // Track A: the home feed, and how much of it is new, for an app that asks.
                route.get("/feed", crate::http::handlers::api::feed::index);
                route.get("/feed/new", crate::http::handlers::api::feed_new::show);
                // Track A: reactions, saved posts and hashtags.
                route
                    .post(
                        "/posts/{post}/reaction",
                        crate::http::handlers::api::post_reactions::store,
                    )
                    .middleware(throttles::reactions());
                route
                    .delete(
                        "/posts/{post}/reaction",
                        crate::http::handlers::api::post_reactions::destroy,
                    )
                    .middleware(throttles::reactions());
                route
                    .post(
                        "/comments/{comment}/reaction",
                        crate::http::handlers::api::comment_reactions::store,
                    )
                    .middleware(throttles::reactions());
                route
                    .delete(
                        "/comments/{comment}/reaction",
                        crate::http::handlers::api::comment_reactions::destroy,
                    )
                    .middleware(throttles::reactions());
                route.get("/saved", crate::http::handlers::api::saved_posts::index);
                route
                    .post("/posts/{post}/save", crate::http::handlers::api::saved_posts::store)
                    .middleware(throttles::saves());
                route
                    .delete("/posts/{post}/save", crate::http::handlers::api::saved_posts::destroy)
                    .middleware(throttles::saves());
                route.get("/tags/{tag}", crate::http::handlers::api::tags::show);
                // Track A: notifications, with a cheap unread count for the app to poll.
                route
                    .get("/notifications", crate::http::handlers::api::notifications::index)
                    .middleware(throttles::notifications());
                route
                    .get(
                        "/notifications/unread",
                        crate::http::handlers::api::unread_notifications::show,
                    )
                    .middleware(throttles::notifications());
                route
                    .post(
                        "/notifications/read",
                        crate::http::handlers::api::notification_reads::store,
                    )
                    .middleware(throttles::notification_reads());
                route.get(
                    "/notification-settings",
                    crate::http::handlers::api::notification_settings::index,
                );
                route
                    .put(
                        "/notification-settings",
                        crate::http::handlers::api::notification_settings::update,
                    )
                    .middleware(throttles::notification_settings());
                // Track A: search, explore, and previews for a long press on a series or character.
                route
                    .get("/search", crate::http::handlers::api::search::index)
                    .middleware(throttles::search());
                route
                    .get("/search/quick", crate::http::handlers::api::search::quick)
                    .middleware(throttles::search());
                route.get("/explore", crate::http::handlers::api::explore::show);
                route
                    .get(
                        "/series/{series:slug}/preview",
                        crate::http::handlers::api::previews::series,
                    )
                    .middleware(throttles::previews());
                route
                    .get(
                        "/characters/{character:slug}/preview",
                        crate::http::handlers::api::previews::character,
                    )
                    .middleware(throttles::previews());
                route.get("/series", series::index);
                route.get("/series/{series:slug}", series::show);
                route.get("/characters/{character:slug}", characters::show);
                route
                    .put("/characters/{character:slug}/oshi", oshi::update)
                    .middleware(throttles::oshi());
                route
                    .delete("/characters/{character:slug}/oshi", oshi::destroy)
                    .middleware(throttles::oshi());
                route
                    .post("/characters/{character:slug}/wishes", birthday_wishes::store)
                    .middleware(throttles::wishes());
                route
                    .post("/places/{place}/stamps", place_stamps::store)
                    .middleware(throttles::stamps());
                route
                    .delete("/places/{place}/stamps", place_stamps::destroy)
                    .middleware(throttles::stamps());
                // Track C (community): friends.
                route.get("/me/friends", friends::index);
                route.get("/me/suggestions", friend_suggestions::index);
                route.get("/users/{user:handle}/friends", friends::show);
                community::api(route);

                route
                    .put("/series/{series:slug}/watchlist", watchlist_entries::update)
                    .middleware(throttles::watchlist());
                route
                    .post(
                        "/series/{series:slug}/episodes/{number}/watched",
                        watched_episodes::store,
                    )
                    .middleware(throttles::watched());

                // track F: API parity
                route.get("/users/{user:handle}/watchlist", watchlists::index);
                route.get("/users/{user:handle}/card", user_cards::show);
                route
                    .post("/me/profile", settings::profile::update)
                    .middleware(throttles::profile_changes())
                    .middleware(LimitUploads::megabytes(20));
                route
                    .put("/me/email", settings::email::update)
                    .middleware(throttles::account_changes());
                route
                    .put("/me/password", settings::password::update)
                    .middleware(throttles::account_changes());
                route.get("/me/security", settings::security::show);
                route
                    .post("/me/two-factor", settings::two_factor::store)
                    .middleware(throttles::account_changes());
                route
                    .delete("/me/two-factor", settings::two_factor::destroy)
                    .middleware(throttles::account_changes());
                route
                    .post("/me/two-factor/confirmation", settings::two_factor_confirmations::store)
                    .middleware(throttles::account_changes());
                route
                    .post("/me/recovery-codes", settings::recovery_codes::store)
                    .middleware(throttles::account_changes());
                route
                    .delete("/me/devices/{id}", settings::devices::destroy)
                    .middleware(throttles::account_changes());
                route
                    .delete("/me/browser-sessions", settings::browser_sessions::destroy)
                    .middleware(throttles::account_changes());
            });
    });
}
