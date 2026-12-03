use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::auth::{
    email_verification, password_reset_links, password_resets, registration, sessions, two_factor_challenge,
    verification_codes,
};
use crate::http::handlers::desk;
use crate::http::handlers::settings;
use crate::http::handlers::{
    birthday_wishes, characters, comment_replies, comments, design, episodes, fan_cards, followers, following, follows,
    home, landing, onboarding, oshi, post_comments, posts, profiles, series, series_lookup, watched_episodes,
    watchlist_entries, watchlists,
};
// Track A: saved posts, hashtags, and the JSON handlers the website shares with the app.
use crate::http::handlers::{api, explore, notifications, previews, saved_posts, search, tags};
// Track B (safety).
use crate::http::handlers::{blocks, mutes, reports};
use crate::http::middleware::{desk_access, onboarded, realtime_grants};
use crate::routes::{channels, throttles};
// track D: messages
use crate::routes::messages;
// Track C (community)
use crate::http::handlers::{friends, profile_friends};
use crate::routes::community;

pub fn routes(route: &mut Router) {
    route.get("/", landing::show);
    route.get("/design", design::show);

    // track D: realtime. Signs the page's subscriptions with its session. A guest is refused by
    // the channel's own check, so this sits outside the signed-in groups, as the framework's
    // `routing.channels` would put it, but with a bucket and the credentials guard.
    route
        .post("/broadcasting/auth", channels::grants())
        .scope_bindings()
        .middleware(throttles::channel_grants())
        .middleware(realtime_grants);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/join", registration::create);
        route.post("/join", registration::store).middleware(throttles::join());
        // track F: API parity. The code page after joining, before anyone is signed in.
        route.get("/join/verify", registration::verify_show);
        route
            .post("/join/verify", registration::verify_store)
            .middleware(throttles::verify());
        route
            .post("/join/verify/resend", registration::verify_resend)
            .middleware(throttles::verify_resend());
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
        route.get("/login/two-step", two_factor_challenge::create);
        route
            .post("/login/two-step", two_factor_challenge::store)
            .middleware(Throttle::per_minute(6).bucket("two-step"));
        route.get("/forgot", password_reset_links::create);
        route
            .post("/forgot", password_reset_links::store)
            .middleware(throttles::forgot());
        route.get("/reset/{token}", password_resets::create);
        route
            .post("/reset", password_resets::store)
            .middleware(throttles::password_resets());
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);
        route.get("/verify", email_verification::show);
        route
            .post("/verify", email_verification::store)
            .middleware(throttles::verify());
        route
            .post("/verify/resend", verification_codes::store)
            .middleware(throttles::verify_resend());
        route.get("/welcome", onboarding::show);
        route
            .post("/welcome/profile", onboarding::profile::store)
            .middleware(throttles::profile_changes())
            .middleware(LimitUploads::megabytes(20));
        route
            .post("/welcome/interests", onboarding::interests::store)
            .middleware(throttles::profile_changes());
    });

    route.middleware(Authenticate).middleware(onboarded).group(|route| {
        // Track A: the home feed reads up to 2,000 follows and 500 series, so it has a limit.
        route.get("/home", home::show).middleware(throttles::feed());
        // Track A: reactions and saves answer JSON from the same handlers as the app's.
        route
            .post("/p/{post}/reaction", api::post_reactions::store)
            .middleware(throttles::reactions());
        route
            .delete("/p/{post}/reaction", api::post_reactions::destroy)
            .middleware(throttles::reactions());
        route
            .post("/comments/{comment}/reaction", api::comment_reactions::store)
            .middleware(throttles::reactions());
        route
            .delete("/comments/{comment}/reaction", api::comment_reactions::destroy)
            .middleware(throttles::reactions());
        route.get("/saved", saved_posts::index);
        route
            .post("/p/{post}/save", api::saved_posts::store)
            .middleware(throttles::saves());
        route
            .delete("/p/{post}/save", api::saved_posts::destroy)
            .middleware(throttles::saves());
        // Track A: notifications. The count and the writes answer JSON from the app's handlers.
        route
            .get("/notifications", notifications::index)
            .middleware(throttles::notifications());
        route
            .get("/notifications/unread", api::unread_notifications::show)
            .middleware(throttles::notifications());
        route
            .post("/notifications/read", api::notification_reads::store)
            .middleware(throttles::notification_reads());
        route.get("/settings/notifications", settings::notifications::edit);
        route
            .put("/settings/notifications", api::notification_settings::update)
            .middleware(throttles::notification_settings());

        route.get("/create", posts::create);
        route.get("/create/series", series_lookup::index);
        route
            .post("/posts", posts::store)
            .middleware(throttles::posts())
            .middleware(LimitUploads::megabytes(45));
        route
            .delete("/p/{post}", posts::destroy)
            .middleware(throttles::deletions());
        route
            .post("/p/{post}/comments", post_comments::store)
            .middleware(throttles::comments());
        route
            .post("/comments/{comment}/replies", comment_replies::store)
            .middleware(throttles::comments());
        route
            .delete("/comments/{comment}", comments::destroy)
            .middleware(throttles::deletions());

        route
            .put("/series/{series:slug}/watchlist", watchlist_entries::update)
            .middleware(throttles::watchlist());
        route
            .delete("/series/{series:slug}/watchlist", watchlist_entries::destroy)
            .middleware(throttles::watchlist());
        route
            .post("/series/{series:slug}/ep/{number}/watched", watched_episodes::store)
            .middleware(throttles::watched());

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
            .post("/@{user:handle}/follow", follows::store)
            .middleware(throttles::follows());
        route
            .delete("/@{user:handle}/follow", follows::destroy)
            .middleware(throttles::follows());

        // track D: messages
        messages::web(route);
        // Track B (safety): blocking and muting, managed in Settings → Safety.
        route
            .post("/@{user:handle}/block", blocks::store)
            .middleware(throttles::blocks());
        route
            .delete("/@{user:handle}/block", blocks::destroy)
            .middleware(throttles::blocks());
        route
            .post("/@{user:handle}/mute", mutes::store)
            .middleware(throttles::blocks());
        route
            .delete("/@{user:handle}/mute", mutes::destroy)
            .middleware(throttles::blocks());
        route.get("/settings/safety", settings::safety::show);
        route.post("/reports", reports::store).middleware(throttles::reports());
        // End of track B.
        // Track C (community): friends, clubs, pages, events and the market.
        route.get("/friends", friends::index);
        community::signed_in(route);

        route.prefix("/settings").group(|route| {
            route.get("/profile", settings::profile::edit);
            route
                .post("/profile", settings::profile::update)
                .middleware(throttles::profile_changes())
                .middleware(LimitUploads::megabytes(20));
            route.get("/account", settings::account::edit);
            route
                .put("/email", settings::email::update)
                .middleware(throttles::account_changes());
            route
                .put("/password", settings::password::update)
                .middleware(throttles::account_changes());
            route.get("/security", settings::security::show);
            route
                .post("/two-factor", settings::two_factor::store)
                .middleware(throttles::account_changes());
            route
                .delete("/two-factor", settings::two_factor::destroy)
                .middleware(throttles::account_changes());
            route
                .post("/two-factor/confirm", settings::two_factor_confirmations::store)
                .middleware(throttles::account_changes());
            route
                .post("/recovery-codes", settings::recovery_codes::store)
                .middleware(throttles::account_changes());
            route
                .delete("/other-sessions", settings::other_sessions::destroy)
                .middleware(throttles::account_changes());
            route
                .delete("/devices/{id}", settings::devices::destroy)
                .middleware(throttles::account_changes());
            route.get("/appearance", settings::appearance::show);
        });

        route.prefix("/desk").middleware(desk_access).group(|route| {
            route.get("/", desk::overview::index);
            // track D: messages
            messages::desk(route);
            route.get("/people", desk::people::index);
            route.get("/people/{user}", desk::people::show);
            route
                .post("/people/{user}/suspension", desk::suspensions::store)
                .middleware(throttles::moderation());
            route
                .delete("/people/{user}/suspension", desk::suspensions::destroy)
                .middleware(throttles::moderation());
            route
                .post("/people/{user}/ban", desk::bans::store)
                .middleware(throttles::moderation());
            route
                .delete("/people/{user}/ban", desk::bans::destroy)
                .middleware(throttles::moderation());
            route.post("/people/{user}/badge", desk::verified_badges::store);
            route.delete("/people/{user}/badge", desk::verified_badges::destroy);
            route.delete("/people/{user}/sessions", desk::person_sessions::destroy);
            route.post("/people/{user}/two-factor-reset", desk::two_factor_resets::store);
            route.get("/roles", desk::roles::index);
            route.put("/roles/{role}", desk::roles::update);
            route.post("/roles/{role}/members", desk::role_assignments::store);
            route.delete("/roles/{role}/members/{user}", desk::role_assignments::destroy);
            route.get("/audit", desk::audit::index);
            route.get("/posts", desk::posts::index);
            route.get("/posts/{post}/pictures/{position}", desk::post_pictures::show);
            route
                .post("/posts/{post}/removal", desk::post_removals::store)
                .middleware(throttles::moderation());
            route
                .delete("/posts/{post}/removal", desk::post_removals::destroy)
                .middleware(throttles::moderation());
            route.get("/comments", desk::comments::index);
            route
                .post("/comments/{comment}/removal", desk::comment_removals::store)
                .middleware(throttles::moderation());
            route
                .delete("/comments/{comment}/removal", desk::comment_removals::destroy)
                .middleware(throttles::moderation());
            // Track A: hashtags.
            route.get("/tags", desk::tags::index);
            route
                .post("/tags/{id}/hiding", desk::tag_hidings::store)
                .middleware(throttles::moderation());
            route
                .delete("/tags/{id}/hiding", desk::tag_hidings::destroy)
                .middleware(throttles::moderation());
            route.get("/catalogue", desk::catalogue::index);
            route.get("/catalogue/new", desk::catalogue::create);
            route.post("/catalogue", desk::catalogue::store);
            route.get("/catalogue/{series:slug}", desk::catalogue::edit);
            route.put("/catalogue/{series:slug}", desk::catalogue::update);
            route.post("/catalogue/{series:slug}/episodes", desk::catalogue_episodes::store);
            route.delete(
                "/catalogue/{series:slug}/places/{place}",
                desk::catalogue_places::destroy,
            );

            // Track B (safety): the Proof desk.
            route.get("/proofs", desk::proofs::index);
            route.get("/proofs/{kind}/{id}", desk::proofs::show);
            route
                .post("/proofs/{kind}/{id}/decision", desk::proofs::decide)
                .middleware(throttles::moderation());
            route.get("/rules", desk::rules::index);
            route.post("/rules", desk::rules::store).middleware(throttles::rules());
            route
                .delete("/rules/{id}", desk::rules::destroy)
                .middleware(throttles::rules());
            // End of track B.
            // Track C (community)
            community::desk(route);
        });
    });

    route.get("/series", series::index);
    route.get("/series/{series:slug}", series::show);
    route.get("/series/{series:slug}/ep/{number}", episodes::show);
    route.get("/characters/{character:slug}", characters::show);
    route.get("/p/{post}", posts::show);
    // Track A: a hashtag's posts.
    route.get("/tags/{tag}", tags::show);
    // Track A: search, explore, and the cards that open over series and character links.
    route.get("/search", search::index).middleware(throttles::search());
    route
        .get("/search/quick", search::quick)
        .middleware(throttles::search());
    route.get("/explore", explore::show);
    route
        .get("/previews/series/{series:slug}", previews::series)
        .middleware(throttles::previews());
    route
        .get("/previews/characters/{character:slug}", previews::character)
        .middleware(throttles::previews());

    route.get("/@{user:handle}", profiles::show);
    route.get("/@{user:handle}/watchlist", watchlists::show);
    route.get("/@{user:handle}/card", fan_cards::show);
    route.get("/@{user:handle}/followers", followers::index);
    route.get("/@{user:handle}/following", following::index);
    // Track C (community)
    route.get("/@{user:handle}/friends", profile_friends::index);
    community::public(route);

    route.fallback(async || laravel::abort(404));
}
