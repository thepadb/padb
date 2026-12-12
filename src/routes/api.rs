use laravel::prelude::*;

use crate::http::handlers::api::{health, parks};

pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(|route| {
        route.get("/health", health::show);
        route.get("/parks", parks::index);
        route.get("/parks/{park}", parks::show);
    });
    route.fallback(async || laravel::abort(404));
}
