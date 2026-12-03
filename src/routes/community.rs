//! Track C (community): the routes for friends' neighbours, clubs, pages, events and the market,
//! kept in one file so the shared route files only gain one line per group. Every write has a
//! throttle bucket from `throttles`.

use laravel::prelude::*;

use crate::http::handlers::api;
use crate::http::handlers::{clubs, desk, events, pages};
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

    route.get("/pages/new", pages::create);
    route.post("/pages", pages::store).middleware(throttles::page_starts());
    route.get("/pages/{page:slug}/manage", pages::edit);
    route
        .put("/pages/{page:slug}", pages::update)
        .middleware(throttles::page_actions());
    route
        .post("/pages/{page:slug}/follow", pages::follow)
        .middleware(throttles::page_actions());
    route
        .delete("/pages/{page:slug}/follow", pages::unfollow)
        .middleware(throttles::page_actions());
    route
        .post("/pages/{page:slug}/managers", pages::add_manager)
        .middleware(throttles::page_actions());
    route
        .delete("/pages/{page:slug}/managers/{user}", pages::remove_manager)
        .middleware(throttles::page_actions());
    route
        .post("/pages/{page:slug}/owner", pages::transfer)
        .middleware(throttles::page_actions());
    route
        .post("/pages/{page:slug}/verification", pages::request_verification)
        .middleware(throttles::page_verifications());

    route.get("/events/new", events::create);
    route
        .post("/events", events::store)
        .middleware(throttles::event_starts());
    route.get("/events/{event}/edit", events::edit);
    route
        .put("/events/{event}", events::update)
        .middleware(throttles::event_actions());
    route
        .post("/events/{event}/cancellation", events::cancel)
        .middleware(throttles::event_actions());
    route
        .put("/events/{event}/rsvp", events::answer)
        .middleware(throttles::event_actions());
    route
        .delete("/events/{event}/rsvp", events::withdraw)
        .middleware(throttles::event_actions());
}

/// Pages anyone may open, signed in or not; each decides what a signed-out visitor sees.
pub fn public(route: &mut Router) {
    route.get("/clubs", clubs::browse::index);
    route.get("/clubs/{club:slug}", clubs::show::show);
    route.get("/p/{post}/pictures/{position}", clubs::pictures::show);
    route.get("/pages", pages::index);
    route.get("/pages/{page:slug}", pages::show);
    route.get("/events", events::index);
    route.get("/events/{event}", events::show);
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
    route.get("/pages", desk::pages::index);
    route.get("/pages/{id}", desk::pages::show);
    route
        .post("/pages/{id}/verification", desk::pages::review)
        .middleware(throttles::moderation());
    route
        .delete("/pages/{id}/verification", desk::pages::unverify)
        .middleware(throttles::moderation());
    route
        .post("/pages/{id}/suspension", desk::pages::suspend)
        .middleware(throttles::moderation());
    route
        .delete("/pages/{id}/suspension", desk::pages::unsuspend)
        .middleware(throttles::moderation());
    route.get("/events", desk::events::index);
    route.get("/events/{id}", desk::events::show);
    route
        .post("/events/{id}/suspension", desk::events::suspend)
        .middleware(throttles::moderation());
    route
        .delete("/events/{id}/suspension", desk::events::unsuspend)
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

    route.get("/pages", api::pages::index);
    route.get("/me/pages", api::pages::mine);
    route
        .post("/pages", api::pages::store)
        .middleware(throttles::page_starts());
    route.get("/pages/{page:slug}", api::pages::show);
    route.get("/pages/{page:slug}/posts", api::pages::posts);
    route
        .put("/pages/{page:slug}", api::pages::update)
        .middleware(throttles::page_actions());
    route
        .put("/pages/{page:slug}/follow", api::pages::follow)
        .middleware(throttles::page_actions());
    route
        .delete("/pages/{page:slug}/follow", api::pages::unfollow)
        .middleware(throttles::page_actions());
    route.get("/pages/{page:slug}/managers", api::pages::managers);
    route
        .post("/pages/{page:slug}/managers", api::pages::add_manager)
        .middleware(throttles::page_actions());
    route
        .delete("/pages/{page:slug}/managers/{user}", api::pages::remove_manager)
        .middleware(throttles::page_actions());
    route
        .post("/pages/{page:slug}/owner", api::pages::transfer)
        .middleware(throttles::page_actions());
    route
        .post("/pages/{page:slug}/verification", api::pages::request_verification)
        .middleware(throttles::page_verifications());

    route.get("/events", api::events::index);
    route.get("/me/events", api::events::mine);
    route.get("/me/event-hosts", api::events::hosts);
    route
        .post("/events", api::events::store)
        .middleware(throttles::event_starts());
    route.get("/events/{event}", api::events::show);
    route.get("/events/{event}/going", api::events::going);
    route
        .put("/events/{event}", api::events::update)
        .middleware(throttles::event_actions());
    route
        .post("/events/{event}/cancellation", api::events::cancel)
        .middleware(throttles::event_actions());
    route
        .put("/events/{event}/rsvp", api::events::answer)
        .middleware(throttles::event_actions());
    route
        .delete("/events/{event}/rsvp", api::events::withdraw)
        .middleware(throttles::event_actions());
}
