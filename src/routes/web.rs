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
    characters, connections, design, episodes, follows, home, landing, onboarding, profiles, series, watched_episodes,
    watchlist_entries, watchlists,
};
use crate::http::middleware::{desk_access, onboarded};

pub fn routes(route: &mut Router) {
    route.get("/", landing::show);
    route.get("/design", design::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/join", registration::create);
        route
            .post("/join", registration::store)
            .middleware(Throttle::per_minute(10).bucket("join"));
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
        route.get("/login/two-step", two_factor_challenge::create);
        route
            .post("/login/two-step", two_factor_challenge::store)
            .middleware(Throttle::per_minute(6).bucket("two-step"));
        route.get("/forgot", password_reset_links::create);
        route
            .post("/forgot", password_reset_links::store)
            .middleware(Throttle::per_minute(4).bucket("forgot"));
        route.get("/reset/{token}", password_resets::create);
        route.post("/reset", password_resets::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);
        route.get("/verify", email_verification::show);
        route
            .post("/verify", email_verification::store)
            .middleware(Throttle::per_minute(6).bucket("verify"));
        route
            .post("/verify/resend", verification_codes::store)
            .middleware(Throttle::per_minute(3).bucket("verify-resend"));
        route.get("/welcome", onboarding::show);
        route
            .post("/welcome/profile", onboarding::profile::store)
            .middleware(LimitUploads::megabytes(20));
        route.post("/welcome/interests", onboarding::interests::store);
    });

    route.middleware(Authenticate).middleware(onboarded).group(|route| {
        route.get("/home", home::show);

        route.put("/series/{series:slug}/watchlist", watchlist_entries::update);
        route.delete("/series/{series:slug}/watchlist", watchlist_entries::destroy);
        route.post("/series/{series:slug}/ep/{number}/watched", watched_episodes::store);

        route.post("/@{user:handle}/follow", follows::store);
        route.delete("/@{user:handle}/follow", follows::destroy);

        route.prefix("/settings").group(|route| {
            route.get("/profile", settings::profile::edit);
            route
                .post("/profile", settings::profile::update)
                .middleware(LimitUploads::megabytes(20));
            route.get("/account", settings::account::edit);
            route.put("/email", settings::email::update);
            route.put("/password", settings::password::update);
            route.get("/security", settings::security::show);
            route.post("/two-factor", settings::two_factor::store);
            route.delete("/two-factor", settings::two_factor::destroy);
            route.post("/two-factor/confirm", settings::two_factor_confirmations::store);
            route.post("/recovery-codes", settings::recovery_codes::store);
            route.delete("/other-sessions", settings::other_sessions::destroy);
            route.delete("/devices/{id}", settings::devices::destroy);
            route.get("/appearance", settings::appearance::show);
        });

        route.prefix("/desk").middleware(desk_access).group(|route| {
            route.get("/", desk::overview::index);
            route.get("/people", desk::people::index);
            route.get("/people/{user}", desk::people::show);
            route.post("/people/{user}/suspension", desk::suspensions::store);
            route.delete("/people/{user}/suspension", desk::suspensions::destroy);
            route.post("/people/{user}/ban", desk::bans::store);
            route.delete("/people/{user}/ban", desk::bans::destroy);
            route.post("/people/{user}/badge", desk::verified_badges::store);
            route.delete("/people/{user}/badge", desk::verified_badges::destroy);
            route.delete("/people/{user}/sessions", desk::person_sessions::destroy);
            route.post("/people/{user}/two-factor-reset", desk::two_factor_resets::store);
            route.get("/roles", desk::roles::index);
            route.put("/roles/{role}", desk::roles::update);
            route.post("/roles/{role}/members", desk::role_assignments::store);
            route.delete("/roles/{role}/members/{user}", desk::role_assignments::destroy);
            route.get("/audit", desk::audit::index);
            route.get("/catalogue", desk::catalogue::index);
            route.get("/catalogue/new", desk::catalogue::create);
            route.post("/catalogue", desk::catalogue::store);
            route.get("/catalogue/{series:slug}", desk::catalogue::edit);
            route.put("/catalogue/{series:slug}", desk::catalogue::update);
            route.post("/catalogue/{series:slug}/episodes", desk::catalogue_episodes::store);
        });
    });

    route.get("/series", series::index);
    route.get("/series/{series:slug}", series::show);
    route.get("/series/{series:slug}/ep/{number}", episodes::show);
    route.get("/characters/{character:slug}", characters::show);

    route.get("/@{user:handle}", profiles::show);
    route.get("/@{user:handle}/watchlist", watchlists::show);
    route.get("/@{user:handle}/followers", connections::followers);
    route.get("/@{user:handle}/following", connections::following);

    route.fallback(async || laravel::abort(404));
}
