use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::guards::ApiTokens;
use crate::http::handlers::api::{
    characters, connections, discover, follows, health, me, meta, profiles, series, tokens,
};

pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(|route| {
        route.get("/meta", meta::show);
        route.get("/health", health::show);
        route
            .post("/tokens", tokens::store)
            .middleware(Throttle::per_minute(10).bucket("api-tokens"));

        route.middleware(Authenticate::via::<ApiTokens>()).group(|route| {
            route.delete("/tokens/current", tokens::destroy);
            route.get("/me", me::show);
            route.get("/users/{user:handle}", profiles::show);
            route.post("/users/{user:handle}/follow", follows::store);
            route.delete("/users/{user:handle}/follow", follows::destroy);
            route.get("/users/{user:handle}/followers", connections::followers);
            route.get("/users/{user:handle}/following", connections::following);
            route.get("/discover", discover::show);
            route.get("/series", series::index);
            route.get("/series/{series:slug}", series::show);
            route.get("/characters/{character:slug}", characters::show);
            route.put("/series/{series:slug}/watchlist", series::update_entry);
            route.post("/series/{series:slug}/episodes/{number}/watched", series::watched);
        });
    });
}
