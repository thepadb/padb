use laravel::prelude::*;

use crate::http::handlers::api::{
    contributors, health, manufacturers, operators, parks, ride_models, rides, shows,
};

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
        route.get("/operators", operators::index);
        route.get("/operators/{operator}", operators::show);
        route.get("/operators/{operator}/revisions", operators::revisions);
        route.get("/rides", rides::index);
        route.get("/rides/{ride}", rides::show);
        route.get("/rides/{ride}/revisions", rides::revisions);
        route.get("/shows", shows::index);
        route.get("/shows/{show}", shows::show);
        route.get("/shows/{show}/revisions", shows::revisions);
        route.get("/ride-models", ride_models::index);
        route.get("/ride-models/{ride_model}", ride_models::show);
        route.get(
            "/ride-models/{ride_model}/revisions",
            ride_models::revisions,
        );
        route.get("/contributors/{username}", contributors::show);
        route.get(
            "/contributors/{username}/revisions",
            contributors::revisions,
        );
    });
    route.fallback(async || laravel::abort(404));
}
