use laravel::prelude::*;

use crate::http::handlers::{design, landing};

pub fn routes(route: &mut Router) {
    route.get("/", landing::show);
    route.get("/design", design::show);

    route.fallback(async || laravel::abort(404));
}
