use crate::http::handlers::api::meet_and_greets;
use crate::http::handlers::api::restaurants;
use crate::http::handlers::api::shops;
use crate::http::handlers::api::walk_throughs;
use laravel::prelude::*;

use crate::http::handlers::api::{
    changes, contributors, countries, destinations, districts, events, health, hotels,
    manufacturers, operators, parks, resorts, ride_models, rides, shows,
};

pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(|route| {
        route.get("/health", health::show);
        route.get("/changes", changes::index);
        route.get("/countries", countries::index);
        route.get("/destinations", destinations::index);
        route.get("/parks", parks::index);
        route.get("/parks/{park}", parks::show);
        route.get("/parks/{park}/revisions", parks::revisions);
        route.get("/resorts", resorts::index);
        route.get("/resorts/{resort}", resorts::show);
        route.get("/resorts/{resort}/revisions", resorts::revisions);
        route.get("/hotels", hotels::index);
        route.get("/hotels/{hotel}", hotels::show);
        route.get("/hotels/{hotel}/revisions", hotels::revisions);
        route.get("/districts", districts::index);
        route.get("/districts/{district}", districts::show);
        route.get("/districts/{district}/revisions", districts::revisions);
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
        route.get("/meet-and-greets", meet_and_greets::index);
        route.get("/meet-and-greets/{meet_and_greet}", meet_and_greets::show);
        route.get(
            "/meet-and-greets/{meet_and_greet}/revisions",
            meet_and_greets::revisions,
        );
        route.get("/walk-throughs", walk_throughs::index);
        route.get("/walk-throughs/{walk_through}", walk_throughs::show);
        route.get(
            "/walk-throughs/{walk_through}/revisions",
            walk_throughs::revisions,
        );
        route.get("/restaurants", restaurants::index);
        route.get("/restaurants/{restaurant}", restaurants::show);
        route.get(
            "/restaurants/{restaurant}/revisions",
            restaurants::revisions,
        );
        route.get("/shops", shops::index);
        route.get("/shops/{shop}", shops::show);
        route.get("/shops/{shop}/revisions", shops::revisions);
        route.get("/events", events::index);
        route.get("/events/{event}", events::show);
        route.get("/events/{event}/revisions", events::revisions);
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
