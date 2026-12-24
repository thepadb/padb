use laravel::prelude::*;

use crate::http::handlers::api::{contributors, health, manufacturers, parks};

pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(|route| {
        route.get("/health", health::show);
        route.get("/parks", parks::index);
        route.get("/parks/{park}", parks::show);
        route.get("/parks/{park}/revisions", parks::revisions);
        route.get("/manufacturers", manufacturers::index);
        route.get("/manufacturers/{manufacturer}", manufacturers::show);
        route.get(
            "/manufacturers/{manufacturer}/revisions",
            manufacturers::revisions,
        );
        route.get("/contributors/{username}", contributors::show);
        route.get(
            "/contributors/{username}/revisions",
            contributors::revisions,
        );
    });
    route.fallback(async || laravel::abort(404));
}
