use laravel::prelude::*;

use crate::http::handlers::api::health;

pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(|route| {
        route.get("/health", health::show);
    });
    route.fallback(async || laravel::abort(404));
}
