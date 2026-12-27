use crate::http::handlers::events;
use crate::http::handlers::meet_and_greets;
use crate::http::handlers::restaurants;
use crate::http::handlers::shops;
use crate::http::handlers::walk_throughs;
use laravel::http::middleware::{
    ConvertEmptyStringsToNull, PreventRequestForgery, Throttle, TrimStrings, ValidateSignature,
};
use laravel::prelude::*;
use laravel::time::ToSpan;

use crate::http::handlers::{
    accounts, api::health, api_keys, browse, contributors, data, destinations, dev_components,
    districts, home, hotels, manufacturers, moderation, not_found, onboarding, operators, parks,
    passkeys, resorts, review, ride_models, rides, settings, shows, web_reads,
};
use crate::http::middleware::require_onboarding;
use crate::models::User;

pub fn routes(route: &mut Router, development: bool) {
    route.middleware(require_onboarding).group(onboarded_routes);
    account_access_routes(route);
    route.get("/health", || async { health::show().await });
    route.get("/data", data::show);
    route.get("/browse/destinations", browse::destinations);
    route.get("/browse/resorts/{resort}/parks", browse::resort_parks);
    route.get("/browse/parks/{park}/rides", browse::rides);
    route.get("/browse/parks/{park}/shows", browse::shows);
    route.get(
        "/browse/parks/{park}/meet-and-greets",
        browse::meet_and_greets,
    );
    route.get("/browse/parks/{park}/walk-throughs", browse::walk_throughs);
    route.get("/browse/parks/{park}/restaurants", browse::restaurants);
    route.get("/browse/parks/{park}/shops", browse::shops);
    route.get("/browse/parks/{park}/events", browse::events);
    route.prefix("/browse/pages").group(|route| {
        route.get("/destinations", web_reads::destinations);
        route.get("/manufacturers", web_reads::manufacturers);
        route.get("/operators", web_reads::operators);
        route.get("/parks", web_reads::parks);
        route.get("/ride-models", web_reads::ride_models);
    });
    route.get(
        "/contributors/{username}/revisions",
        web_reads::contributor_revisions,
    );
    route.get(
        "/districts/{district}/revisions",
        web_reads::district_revisions,
    );
    route.get("/events/{event}/revisions", web_reads::event_revisions);
    route.get("/hotels/{hotel}/revisions", web_reads::hotel_revisions);
    route.get(
        "/manufacturers/{manufacturer}/revisions",
        web_reads::manufacturer_revisions,
    );
    route.get(
        "/meet-and-greets/{meet_and_greet}/revisions",
        web_reads::meet_and_greet_revisions,
    );
    route.get(
        "/operators/{operator}/revisions",
        web_reads::operator_revisions,
    );
    route.get("/parks/{park}/revisions", web_reads::park_revisions);
    route.get("/resorts/{resort}/revisions", web_reads::resort_revisions);
    route.get(
        "/restaurants/{restaurant}/revisions",
        web_reads::restaurant_revisions,
    );
    route.get(
        "/ride-models/{ride_model}/revisions",
        web_reads::ride_model_revisions,
    );
    route.get("/rides/{ride}/revisions", web_reads::ride_revisions);
    route.get("/shops/{shop}/revisions", web_reads::shop_revisions);
    route.get("/shows/{show}/revisions", web_reads::show_revisions);
    route.get(
        "/walk-throughs/{walk_through}/revisions",
        web_reads::walk_through_revisions,
    );
    route.middleware(require_onboarding).group(|route| {
        // See ADR 0025.
        route.get("/docs/api", laravel_openapi::docs_ui);
        route.get("/docs/api.json", laravel_openapi::docs_json);
        if development {
            route.get("/dev/components", || async { dev_components::show().await });
        }
        route
            .fallback(not_found::show)
            .without_middleware::<PreventRequestForgery>();
    });
}

fn onboarded_routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/parks", parks::index);
    route
        .get("/parks/new", parks::new_park)
        .middleware(parks::require_park_contributor);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(parks::require_park_contributor)
        .group(|route| {
            route.post("/parks", parks::store);
            route.post("/parks/{park}/name", parks::change_name);
        });
    route
        .post("/parks/{park}/country", parks::change_country)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks/{park}/status", parks::change_status)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks/{park}/areas", parks::change_areas)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks/{park}/name-history", parks::change_name_history)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks/{park}/status-history", parks::change_status_history)
        .middleware(parks::require_park_contributor);
    route
        .get("/parks/{park}/rides/new", rides::new_ride)
        .middleware(rides::require_ride_contributor);
    route
        .get("/parks/{park}/shows/new", shows::new_show)
        .middleware(shows::require_show_contributor);
    route
        .get(
            "/parks/{park}/meet-and-greets/new",
            meet_and_greets::new_meet_and_greet,
        )
        .middleware(meet_and_greets::require_meet_and_greet_contributor);
    route
        .get(
            "/parks/{park}/walk-throughs/new",
            walk_throughs::new_walk_through,
        )
        .middleware(walk_throughs::require_walk_through_contributor);
    route
        .get("/parks/{park}/restaurants/new", restaurants::new_restaurant)
        .middleware(restaurants::require_restaurant_contributor);
    route
        .get("/parks/{park}/shops/new", shops::new_shop)
        .middleware(shops::require_shop_contributor);
    route
        .get(
            "/hotels/{hotel}/restaurants/new",
            restaurants::new_hotel_restaurant,
        )
        .middleware(restaurants::require_restaurant_contributor);
    route
        .get("/hotels/{hotel}/shops/new", shops::new_hotel_shop)
        .middleware(shops::require_shop_contributor);
    route
        .get(
            "/districts/{district}/restaurants/new",
            restaurants::new_district_restaurant,
        )
        .middleware(restaurants::require_restaurant_contributor);
    route
        .get("/districts/{district}/shops/new", shops::new_district_shop)
        .middleware(shops::require_shop_contributor);
    route
        .get("/parks/{park}/events/new", events::new_event)
        .middleware(events::require_event_contributor);
    route
        .post(
            "/parks/{park}/operator-history",
            parks::change_operator_history,
        )
        .middleware(parks::require_park_contributor);
    route.get("/parks/{park}", parks::show);
    route.get("/destinations", destinations::index);
    route.get("/resorts/{resort}", resorts::show);
    route.get("/hotels/{hotel}", hotels::show);
    route.get("/districts/{district}", districts::show);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(parks::require_park_contributor)
        .group(|route| {
            route.post("/resorts", resorts::store);
            route.post("/resorts/{resort}/name", resorts::change_name);
            route.post("/resorts/{resort}/hotels", hotels::store);
            route.post("/hotels/{hotel}/name", hotels::change_name);
            route.post("/resorts/{resort}/districts", districts::store);
            route.post("/districts/{district}/name", districts::change_name);
        });
    route
        .middleware(parks::require_park_contributor)
        .group(|route| {
            route.get("/resorts/new", resorts::new_resort);
            route.get("/resorts/{resort}/hotels/new", hotels::new_hotel);
            route.post("/hotels/{hotel}/status", hotels::change_status);
            route.post("/hotels/{hotel}/name-history", hotels::change_name_history);
            route.post(
                "/hotels/{hotel}/status-history",
                hotels::change_status_history,
            );
            route.get("/resorts/{resort}/districts/new", districts::new_district);
            route.post("/districts/{district}/status", districts::change_status);
            route.post(
                "/districts/{district}/name-history",
                districts::change_name_history,
            );
            route.post(
                "/districts/{district}/status-history",
                districts::change_status_history,
            );
            route.post("/resorts/{resort}/country", resorts::change_country);
            route.post("/resorts/{resort}/status", resorts::change_status);
            route.post(
                "/resorts/{resort}/name-history",
                resorts::change_name_history,
            );
            route.post(
                "/resorts/{resort}/status-history",
                resorts::change_status_history,
            );
            route.post(
                "/resorts/{resort}/operator-history",
                resorts::change_operator_history,
            );
            route.post("/parks/{park}/resort", parks::change_resort);
        });
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(rides::require_ride_contributor)
        .group(|route| {
            route.post("/rides", rides::store);
            route.post("/rides/{ride}/name", rides::change_name);
        });
    route
        .post("/rides/{ride}/status", rides::change_status)
        .middleware(rides::require_ride_contributor);
    route
        .post("/rides/{ride}/details", rides::change_details)
        .middleware(rides::require_ride_contributor);
    route
        .post("/rides/{ride}/name-history", rides::change_name_history)
        .middleware(rides::require_ride_contributor);
    route
        .post("/rides/{ride}/status-history", rides::change_status_history)
        .middleware(rides::require_ride_contributor);
    route.get("/rides/{ride}", rides::show);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(shows::require_show_contributor)
        .group(|route| {
            route.post("/shows", shows::store);
            route.post("/shows/{show}/name", shows::change_name);
        });
    route
        .post("/shows/{show}/status", shows::change_status)
        .middleware(shows::require_show_contributor);
    route
        .post("/shows/{show}/details", shows::change_details)
        .middleware(shows::require_show_contributor);
    route
        .post("/shows/{show}/name-history", shows::change_name_history)
        .middleware(shows::require_show_contributor);
    route
        .post("/shows/{show}/status-history", shows::change_status_history)
        .middleware(shows::require_show_contributor);
    route.get("/shows/{show}", shows::show);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(meet_and_greets::require_meet_and_greet_contributor)
        .group(|route| {
            route.post("/meet-and-greets", meet_and_greets::store);
            route.post(
                "/meet-and-greets/{meet_and_greet}/name",
                meet_and_greets::change_name,
            );
        });
    route
        .post(
            "/meet-and-greets/{meet_and_greet}/status",
            meet_and_greets::change_status,
        )
        .middleware(meet_and_greets::require_meet_and_greet_contributor);
    route
        .post(
            "/meet-and-greets/{meet_and_greet}/details",
            meet_and_greets::change_details,
        )
        .middleware(meet_and_greets::require_meet_and_greet_contributor);
    route
        .post(
            "/meet-and-greets/{meet_and_greet}/name-history",
            meet_and_greets::change_name_history,
        )
        .middleware(meet_and_greets::require_meet_and_greet_contributor);
    route
        .post(
            "/meet-and-greets/{meet_and_greet}/status-history",
            meet_and_greets::change_status_history,
        )
        .middleware(meet_and_greets::require_meet_and_greet_contributor);
    route.get("/meet-and-greets/{meet_and_greet}", meet_and_greets::show);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(walk_throughs::require_walk_through_contributor)
        .group(|route| {
            route.post("/walk-throughs", walk_throughs::store);
            route.post(
                "/walk-throughs/{walk_through}/name",
                walk_throughs::change_name,
            );
        });
    route
        .post(
            "/walk-throughs/{walk_through}/status",
            walk_throughs::change_status,
        )
        .middleware(walk_throughs::require_walk_through_contributor);
    route
        .post(
            "/walk-throughs/{walk_through}/details",
            walk_throughs::change_details,
        )
        .middleware(walk_throughs::require_walk_through_contributor);
    route
        .post(
            "/walk-throughs/{walk_through}/name-history",
            walk_throughs::change_name_history,
        )
        .middleware(walk_throughs::require_walk_through_contributor);
    route
        .post(
            "/walk-throughs/{walk_through}/status-history",
            walk_throughs::change_status_history,
        )
        .middleware(walk_throughs::require_walk_through_contributor);
    route.get("/walk-throughs/{walk_through}", walk_throughs::show);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(restaurants::require_restaurant_contributor)
        .group(|route| {
            route.post("/restaurants", restaurants::store);
            route.post("/restaurants/{restaurant}/name", restaurants::change_name);
        });
    route
        .post(
            "/restaurants/{restaurant}/status",
            restaurants::change_status,
        )
        .middleware(restaurants::require_restaurant_contributor);
    route
        .post(
            "/restaurants/{restaurant}/details",
            restaurants::change_details,
        )
        .middleware(restaurants::require_restaurant_contributor);
    route
        .post(
            "/restaurants/{restaurant}/name-history",
            restaurants::change_name_history,
        )
        .middleware(restaurants::require_restaurant_contributor);
    route
        .post(
            "/restaurants/{restaurant}/status-history",
            restaurants::change_status_history,
        )
        .middleware(restaurants::require_restaurant_contributor);
    route.get("/restaurants/{restaurant}", restaurants::show);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(shops::require_shop_contributor)
        .group(|route| {
            route.post("/shops", shops::store);
            route.post("/shops/{shop}/name", shops::change_name);
        });
    route
        .post("/shops/{shop}/status", shops::change_status)
        .middleware(shops::require_shop_contributor);
    route
        .post("/shops/{shop}/details", shops::change_details)
        .middleware(shops::require_shop_contributor);
    route
        .post("/shops/{shop}/name-history", shops::change_name_history)
        .middleware(shops::require_shop_contributor);
    route
        .post("/shops/{shop}/status-history", shops::change_status_history)
        .middleware(shops::require_shop_contributor);
    route.get("/shops/{shop}", shops::show);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(events::require_event_contributor)
        .group(|route| {
            route.post("/events", events::store);
            route.post("/events/{event}/name", events::change_name);
        });
    route
        .middleware(events::require_event_contributor)
        .group(|route| {
            route.post("/events/{event}/details", events::change_details);
            route.post("/events/{event}/name-history", events::change_name_history);
            route.post("/events/{event}/occurrences", events::change_occurrences);
        });
    route.get("/events/{event}", events::show);
    route.get("/manufacturers", manufacturers::index);
    route
        .get("/manufacturers/new", manufacturers::new_manufacturer)
        .middleware(manufacturers::require_manufacturer_contributor);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(manufacturers::require_manufacturer_contributor)
        .group(|route| {
            route.post("/manufacturers", manufacturers::store);
            route.post(
                "/manufacturers/{manufacturer}/name",
                manufacturers::change_name,
            );
        });
    route
        .post(
            "/manufacturers/{manufacturer}/country",
            manufacturers::change_country,
        )
        .middleware(manufacturers::require_manufacturer_contributor);
    route
        .post(
            "/manufacturers/{manufacturer}/name-history",
            manufacturers::change_name_history,
        )
        .middleware(manufacturers::require_manufacturer_contributor);
    route.get("/manufacturers/{manufacturer}", manufacturers::show);
    route.get("/operators", operators::index);
    route
        .get("/operators/new", operators::new_operator)
        .middleware(operators::require_operator_contributor);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(operators::require_operator_contributor)
        .group(|route| {
            route.post("/operators", operators::store);
            route.post("/operators/{operator}/name", operators::change_name);
        });
    route
        .post("/operators/{operator}/country", operators::change_country)
        .middleware(operators::require_operator_contributor);
    route
        .post(
            "/operators/{operator}/name-history",
            operators::change_name_history,
        )
        .middleware(operators::require_operator_contributor);
    route.get("/operators/{operator}", operators::show);
    route.get("/ride-models", ride_models::index);
    route
        .get("/ride-models/new", ride_models::new_ride_model)
        .middleware(ride_models::require_ride_model_contributor);
    route
        .without_middleware::<TrimStrings>()
        .without_middleware::<ConvertEmptyStringsToNull>()
        .middleware(TrimStrings::except(["name"]))
        .middleware(ConvertEmptyStringsToNull::default())
        .middleware(ride_models::require_ride_model_contributor)
        .group(|route| {
            route.post("/ride-models", ride_models::store);
            route.post("/ride-models/{ride_model}/name", ride_models::change_name);
        });
    route
        .post(
            "/ride-models/{ride_model}/details",
            ride_models::change_details,
        )
        .middleware(ride_models::require_ride_model_contributor);
    route
        .post(
            "/ride-models/{ride_model}/name-history",
            ride_models::change_name_history,
        )
        .middleware(ride_models::require_ride_model_contributor);
    route.get("/ride-models/{ride_model}", ride_models::show);
    route.get("/contributors/{username}", contributors::show);
    route.post("/contributors/{username}/ban", moderation::ban);
    route.post(
        "/contributors/{username}/api-keys/{api_key}/block",
        moderation::block_api_key,
    );
    route.post(
        "/contributors/{username}/api-keys/{api_key}/unblock",
        moderation::unblock_api_key,
    );
    route.get("/moderation/api-keys", moderation::api_keys);
    route.post("/contributors/{username}/unban", moderation::unban);
    route.post("/contributors/{username}/role", moderation::change_role);
    route.post("/contributors/{username}/promote", moderation::promote);
    route.post("/contributors/{username}/demote", moderation::demote);
    route.get("/sign-up", accounts::sign_up_page);
    route.post("/sign-up", accounts::sign_up);
    route.get("/forgot-password", accounts::forgot_password_page);
    route.post("/forgot-password", accounts::request_password_reset);
    route.get("/reset-password/{token}", accounts::reset_password_page);
    route.post("/reset-password", accounts::reset_password);
    route.get("/settings", settings::show);
    route.get("/settings/revisions", settings::revisions);
    route.get("/settings/api-keys", api_keys::show);
    route.post("/settings/api-keys", api_keys::store);
    route.delete("/settings/api-keys/{api_key}", api_keys::revoke);
    route.get("/review", review::show);
    route.post("/revisions/{revision}/accept", review::accept);
    route.post("/revisions/{revision}/reject", review::reject);
    route.post("/revisions/{revision}/withdraw", review::withdraw);
    route.post("/settings/username", settings::rename);
    route.post("/settings/password", settings::change_password);
    route.post(
        "/settings/sign-out-everywhere",
        settings::sign_out_everywhere,
    );
    route.get("/accept-terms", onboarding::accept_terms_page);
    route.post("/accept-terms", onboarding::accept_terms);
    route.get("/check-your-email", accounts::check_your_email);
}

fn account_access_routes(route: &mut Router) {
    route.get("/sign-in", accounts::sign_in_page);
    route.post("/sign-in", accounts::sign_in);
    route.get("/sign-in-link", accounts::sign_in_link_page);
    route.post("/sign-in-link", accounts::request_sign_in_link);
    route.get("/sign-in-link/{token}", accounts::consume_sign_in_link);
    route.post("/sign-in-link/{token}", accounts::confirm_sign_in_link);
    route.post("/sign-out", accounts::sign_out);
    route.get("/welcome", onboarding::welcome_page);
    route.post("/welcome", onboarding::onboard);
    route.post("/account/delete", settings::delete_account);
    let throttle = || Throttle::per(crate::app::PASSKEY_ATTEMPTS_PER_MINUTE, 1.minutes());
    route
        .get("/passkeys/login/options", passkeys::login_options)
        .middleware(throttle());
    route
        .post("/passkeys/login", passkeys::login)
        .middleware(throttle());
    route
        .get(
            "/user/passkeys/options",
            laravel_passkey::http::registration_options::<User>,
        )
        .middleware(passkeys::manage)
        .middleware(throttle());
    route
        .post("/user/passkeys", laravel_passkey::http::store::<User>)
        .middleware(passkeys::manage)
        .middleware(throttle());
    route
        .delete("/user/passkeys/{passkey}", passkeys::remove)
        .middleware(passkeys::manage);
    route.get("/terms", onboarding::terms_page);
    route
        .get("/verify-email/{token}", accounts::verify_email)
        .middleware(ValidateSignature);
    route
        .post("/verify-email/{token}", accounts::confirm_verify_email)
        .middleware(ValidateSignature);
}
