//! Track D's routes: messages on the website and in the app, and The Desk's conversations. Each
//! function is called from inside the matching group in `web.rs` or `api.rs`, so these routes sit
//! behind the same sign-in, onboarding and Desk checks as their neighbours.

use laravel::prelude::*;

use crate::http::handlers::api::conversations as api;
use crate::http::handlers::desk::conversations as desk;
use crate::http::handlers::messages;
use crate::routes::throttles;

/// Inside the signed-in, onboarded group.
pub fn web(route: &mut Router) {
    route.get("/messages", messages::index);
    route.get("/messages/new", messages::create);
    route.get("/messages/pulse", messages::pulse);
    route
        .post("/messages", messages::store)
        .middleware(throttles::conversations());
    route
        .put("/messages/receipts", messages::receipts)
        .middleware(throttles::conversation_changes());
    route.get("/messages/{conversation}", messages::show);
    route
        .post("/messages/{conversation}/messages", messages::send)
        .middleware(throttles::messages());
    route
        .post("/messages/{conversation}/read", messages::read)
        .middleware(throttles::message_reads());
    route
        .post("/messages/{conversation}/typing", messages::typing)
        .middleware(throttles::typing());
    route
        .post("/messages/{conversation}/acceptance", messages::accept)
        .middleware(throttles::conversation_changes());
    route
        .delete("/messages/{conversation}/acceptance", messages::decline)
        .middleware(throttles::conversation_changes());
    route.get("/messages/{conversation}/settings", messages::settings);
    route
        .put("/messages/{conversation}/settings", messages::update)
        .middleware(throttles::conversation_changes());
    route
        .post("/messages/{conversation}/members", messages::add_members)
        .middleware(throttles::conversation_changes());
    route
        .put("/messages/{conversation}/members/{user:handle}", messages::set_role)
        .middleware(throttles::conversation_changes());
    route
        .delete(
            "/messages/{conversation}/members/{user:handle}",
            messages::remove_member,
        )
        .middleware(throttles::conversation_changes());
}

/// Inside the token-guarded `/api/v1` group.
pub fn api(route: &mut Router) {
    route.get("/conversations", api::index);
    route.get("/conversations/pulse", api::pulse);
    route
        .post("/conversations", api::store)
        .middleware(throttles::conversations());
    route.get("/conversations/{conversation}", api::show);
    route
        .put("/conversations/{conversation}", api::update)
        .middleware(throttles::conversation_changes());
    route
        .post("/conversations/{conversation}/messages", api::send)
        .middleware(throttles::messages());
    route
        .post("/conversations/{conversation}/read", api::read)
        .middleware(throttles::message_reads());
    route
        .post("/conversations/{conversation}/typing", api::typing)
        .middleware(throttles::typing());
    route
        .post("/conversations/{conversation}/acceptance", api::accept)
        .middleware(throttles::conversation_changes());
    route
        .delete("/conversations/{conversation}/acceptance", api::decline)
        .middleware(throttles::conversation_changes());
    route
        .post("/conversations/{conversation}/members", api::add_members)
        .middleware(throttles::conversation_changes());
    route
        .put("/conversations/{conversation}/members/{user:handle}", api::set_role)
        .middleware(throttles::conversation_changes());
    route
        .delete(
            "/conversations/{conversation}/members/{user:handle}",
            api::remove_member,
        )
        .middleware(throttles::conversation_changes());
    route.get("/contacts", api::contacts);
    route
        .put("/me/read-receipts", api::receipts)
        .middleware(throttles::conversation_changes());
}

/// Inside The Desk's group.
pub fn desk(route: &mut Router) {
    route.get("/conversations", desk::index);
    route.get("/conversations/{conversation}", desk::show);
    route
        .post("/conversations/{conversation}/reported/{message}", desk::read_reported)
        .middleware(throttles::moderation());
}
