use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{api::health, dev_components, home, not_found, parks};

pub fn routes(route: &mut Router, development: bool) {
    route.get("/", home::show);
    route.get("/parks", parks::index);
    route.get("/parks/{park}", parks::show);
    route.get("/health", || async { health::show().await });
    // See ADR 0025.
    route.get("/docs/api", laravel_openapi::docs_ui);
    route.get("/docs/api.json", laravel_openapi::docs_json);
    if development {
        route.get("/dev/components", || async { dev_components::show().await });
    }
    route
        .fallback(not_found::show)
        .without_middleware::<PreventRequestForgery>();
}
