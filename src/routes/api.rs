use laravel::auth::Authenticate;
use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::api::{
    birthday_wishes, characters, comment_replies, comments, discover, episode_posts, fan_cards, followers, following,
    follows, health, me, meta, oshi, place_stamps, post_comments, posts, profiles, series, tokens, upcoming,
    user_posts, watched_episodes, watchlist_entries,
};
use crate::routes::throttles;
use crate::services::api_tokens::ApiTokens;

pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(|route| {
        route.get("/meta", meta::show);
        route.get("/health", health::show);
        route
            .post("/tokens", tokens::store)
            .middleware(Throttle::per_minute(10).bucket("api-tokens"));

        // The throttle comes after the guard, so it counts per fan rather than per address.
        route
            .middleware(Authenticate::via::<ApiTokens>())
            .middleware(throttles::api())
            .group(|route| {
                route.delete("/tokens/current", tokens::destroy);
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
                route
                    .put("/series/{series:slug}/watchlist", watchlist_entries::update)
                    .middleware(throttles::watchlist());
                route
                    .post(
                        "/series/{series:slug}/episodes/{number}/watched",
                        watched_episodes::store,
                    )
                    .middleware(throttles::watched());
            });
    });
}
