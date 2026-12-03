use laravel::auth::Authenticate;
use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::api::{
    birthday_wishes, characters, comment_replies, comments, discover, episode_posts, fan_cards, followers, following,
    follows, health, me, meta, oshi, place_stamps, post_comments, posts, profiles, series, tokens, upcoming,
    user_posts, watched_episodes, watchlist_entries,
};
// Track B (safety).
use crate::http::handlers::api::{blocks, decisions, mutes, reports};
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
