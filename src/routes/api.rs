use laravel::prelude::*;

use crate::http::handlers::api::{health, meta};

pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(|route| {
        route.get("/meta", meta::show);
        route.get("/health", health::show);
    });
}
