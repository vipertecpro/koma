//! Track C (community): the routes for friends' neighbours, clubs, pages, events and the market,
//! kept in one file so the shared route files only gain one line per group. Every write has a
//! throttle bucket from `throttles`.

use laravel::prelude::*;

use crate::http::handlers::api;
use crate::http::handlers::{clubs, desk};
use crate::routes::throttles;

/// Inside the signed-in, onboarded group of `web.rs`.
pub fn signed_in(route: &mut Router) {
    route.get("/clubs/new", clubs::browse::create);
    route
        .post("/clubs", clubs::browse::store)
        .middleware(throttles::club_starts());
    route.get("/clubs/{club:slug}/manage", clubs::manage::edit);
    route
        .put("/clubs/{club:slug}", clubs::manage::update)
        .middleware(throttles::club_actions());
    route
        .post("/clubs/{club:slug}/membership", clubs::memberships::store)
        .middleware(throttles::club_actions());
    route
        .delete("/clubs/{club:slug}/membership", clubs::memberships::destroy)
        .middleware(throttles::club_actions());
    route
        .post("/clubs/{club:slug}/requests/{user}/approval", clubs::requests::store)
        .middleware(throttles::club_actions());
    route
        .delete("/clubs/{club:slug}/requests/{user}", clubs::requests::destroy)
        .middleware(throttles::club_actions());
    route
        .put("/clubs/{club:slug}/members/{user}", clubs::members::update)
        .middleware(throttles::club_actions());
    route
        .delete("/clubs/{club:slug}/members/{user}", clubs::members::destroy)
        .middleware(throttles::club_actions());
    route
        .post("/clubs/{club:slug}/notices", clubs::notices::store)
        .middleware(throttles::club_actions());
    route
        .delete("/clubs/{club:slug}/notices/{notice}", clubs::notices::destroy)
        .middleware(throttles::club_actions());
    route
        .post("/clubs/{club:slug}/owner", clubs::owner::store)
        .middleware(throttles::club_actions());
}

/// Pages anyone may open, signed in or not; each decides what a signed-out visitor sees.
pub fn public(route: &mut Router) {
    route.get("/clubs", clubs::browse::index);
    route.get("/clubs/{club:slug}", clubs::show::show);
    route.get("/p/{post}/pictures/{position}", clubs::pictures::show);
}

/// Inside The Desk's group in `web.rs`.
pub fn desk(route: &mut Router) {
    route.get("/clubs", desk::clubs::index);
    route.get("/clubs/{id}", desk::clubs::show);
    route
        .post("/clubs/{id}/suspension", desk::clubs::suspend)
        .middleware(throttles::moderation());
    route
        .delete("/clubs/{id}/suspension", desk::clubs::unsuspend)
        .middleware(throttles::moderation());
    route
        .post("/clubs/{id}/owner", desk::clubs::transfer)
        .middleware(throttles::moderation());
}

/// Inside the token-authenticated group of `api.rs`.
pub fn api(route: &mut Router) {
    route.get("/clubs", api::clubs::index);
    route.get("/me/clubs", api::clubs::mine);
    route
        .post("/clubs", api::clubs::store)
        .middleware(throttles::club_starts());
    route.get("/clubs/{club:slug}", api::clubs::show);
    route.get("/clubs/{club:slug}/posts", api::clubs::posts);
    route.get("/clubs/{club:slug}/members", api::clubs::members);
    route
        .put("/clubs/{club:slug}", api::clubs::update)
        .middleware(throttles::club_actions());
    route
        .post("/clubs/{club:slug}/membership", api::clubs::join)
        .middleware(throttles::club_actions());
    route
        .delete("/clubs/{club:slug}/membership", api::clubs::leave)
        .middleware(throttles::club_actions());
    route.get("/clubs/{club:slug}/requests", api::clubs::requests);
    route
        .post("/clubs/{club:slug}/requests/{user}/approval", api::clubs::approve)
        .middleware(throttles::club_actions());
    route
        .delete("/clubs/{club:slug}/requests/{user}", api::clubs::decline)
        .middleware(throttles::club_actions());
    route
        .put("/clubs/{club:slug}/members/{user}", api::clubs::set_role)
        .middleware(throttles::club_actions());
    route
        .delete("/clubs/{club:slug}/members/{user}", api::clubs::expel)
        .middleware(throttles::club_actions());
    route
        .post("/clubs/{club:slug}/notices", api::clubs::post_notice)
        .middleware(throttles::club_actions());
    route
        .delete("/clubs/{club:slug}/notices/{notice}", api::clubs::delete_notice)
        .middleware(throttles::club_actions());
    route
        .post("/clubs/{club:slug}/owner", api::clubs::transfer)
        .middleware(throttles::club_actions());
    route.get("/posts/{post}/pictures/{position}", clubs::pictures::show_api);
}
