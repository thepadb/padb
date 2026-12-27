use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, OgType};
use laravel::http::header::{HeaderName, RETRY_AFTER};
use laravel::http::middleware::{ConvertEmptyStringsToNull, TrimStrings};
use laravel::{Application, inertia, model};
use laravel_passkey::{PasskeysConfig, PasskeysServiceProvider};
use serde_json::json;

use crate::http::handlers::events::EventPath;
use crate::http::handlers::manufacturers::ManufacturerPath;
use crate::http::handlers::meet_and_greets::MeetAndGreetPath;
use crate::http::handlers::operators::OperatorPath;
use crate::http::handlers::restaurants::RestaurantPath;
use crate::http::handlers::ride_models::RideModelPath;
use crate::http::handlers::rides::RidePath;
use crate::http::handlers::shops::ShopPath;
use crate::http::handlers::shows::ShowPath;
use crate::http::handlers::walk_throughs::WalkThroughPath;
use crate::http::handlers::{accounts::AccountsConfig, api, contributors::ContributorPath};
use crate::http::middleware::{
    ApiRateLimitConfig, HandleInertiaRequests, check_session_version, read_only_database,
    render_rate_limit, throttle_public_api,
};
use crate::http::resources::country::CountriesResource;
use crate::http::resources::destination::DestinationPageResource;
use crate::http::resources::district::{DistrictDetailResource, DistrictPageResource};
use crate::http::resources::event::{EventPageResource, EventResource};
use crate::http::resources::hotel::{HotelDetailResource, HotelPageResource};
use crate::http::resources::manufacturer::{ManufacturerPageResource, ManufacturerResource};
use crate::http::resources::meet_and_greet::{MeetAndGreetPageResource, MeetAndGreetResource};
use crate::http::resources::operator::{OperatorPageResource, OperatorResource};
use crate::http::resources::resort::{ResortDetailResource, ResortPageResource};
use crate::http::resources::restaurant::{RestaurantPageResource, RestaurantResource};
use crate::http::resources::ride::{RidePageResource, RideResource};
use crate::http::resources::ride_model::{RideModelPageResource, RideModelResource};
use crate::http::resources::shop::{ShopPageResource, ShopResource};
use crate::http::resources::show::{ShowPageResource, ShowResource};
use crate::http::resources::walk_through::{WalkThroughPageResource, WalkThroughResource};
use crate::http::resources::{
    ContributorProfile, ErrorBody, ParkPageResource, ParkResource, RevisionPage,
};
use crate::mail::{SmtpConfig, SmtpTransport};
use crate::models::User;
use crate::models::review::ReviewConfig;
use crate::routes;

pub const NAME: &str = "Parks & Attractions Database";
pub const PASSKEY_ATTEMPTS_PER_MINUTE: u32 = 60;
/// The proxies whose `X-Forwarded-*` headers the app believes, from `TRUSTED_PROXIES`.
pub struct ProxiesConfig {
    pub trusted: Vec<String>,
}

const DESCRIPTION: &str = "An open, community-edited database of parks, rides and attractions.";

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        // See ADR 0025.
        .with_providers(|providers| {
            providers.add(
                PasskeysServiceProvider::<User>::new()
                    .ignore_routes()
                    .authorize_login_using(|_, user, _| {
                        Ok(user.email.is_some()
                            && user.email_verified_at.is_some()
                            && user.has_completed_onboarding())
                    }),
            );
            providers.add(typegen::TypegenServiceProvider::default());
            providers.add(
                laravel_openapi::OpenApiServiceProvider::new()
                    .ignore_default_routes()
                    .with_operation_transformers(|operation, _| {
                        operation.responses.insert(
                            "429".into(),
                            json!({
                                "description": "The client IP's request allowance has been exhausted",
                                "content": {
                                    "application/json": {
                                        "schema": {"$ref": "#/components/schemas/ErrorBody"}
                                    }
                                },
                                "headers": {
                                    "Retry-After": {
                                        "description": "Seconds to wait before retrying",
                                        "schema": {"type": "integer"}
                                    },
                                    "X-RateLimit-Reset": {
                                        "description": "Unix timestamp when the allowance resets",
                                        "schema": {"type": "integer"}
                                    }
                                }
                            }),
                        );
                        for response in operation.responses.values_mut() {
                            response["headers"]["X-RateLimit-Limit"] = json!({
                                "description": "Requests allowed per minute for the client IP (default 60)",
                                "schema": {"type": "integer"}
                            });
                            response["headers"]["X-RateLimit-Remaining"] = json!({
                                "description": "Requests remaining in the current window",
                                "schema": {"type": "integer"}
                            });
                        }
                    })
                    .operation(api::health::show, |operation| {
                        operation
                            .summary("Health check")
                            .tag("System")
                            .unauthenticated()
                            .response_with::<String>(200, "Service is healthy")
                    })
                    .operation(api::countries::index, |operation| {
                        operation
                            .summary("List Countries")
                            .tag("Countries")
                            .unauthenticated()
                            .response_with::<CountriesResource>(
                                200,
                                "Countries and Destination counts",
                            )
                    })
                    .operation(api::destinations::index, |operation| {
                        operation
                            .summary("List Destinations")
                            .tag("Destinations")
                            .unauthenticated()
                            .query::<api::destinations::ListDestinationsQuery>()
                            .response_with::<DestinationPageResource>(200, "A page of Resorts with their Parks and standalone Parks, oldest first")
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or country")
                    })
                    .operation(api::parks::index, |operation| {
                        operation
                            .summary("List Parks")
                            .tag("Parks")
                            .unauthenticated()
                            .query::<api::parks::ListParksQuery>()
                            .response_with::<ParkPageResource>(200, "A page of Parks")
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or country")
                    })
                    .operation(api::parks::show, |operation| {
                        operation
                            .summary("Get a Park")
                            .tag("Parks")
                            .unauthenticated()
                            .path::<api::parks::ParkPath>()
                            .response_with::<ParkResource>(200, "The requested Park")
                            .response_with::<ErrorBody>(400, "Not a Park ID")
                            .response_with::<ErrorBody>(404, "No Park with that ID")
                            .response_with::<api::parks::ParkRemoved>(410, "The Park was removed")
                    })
                    .operation(api::parks::revisions, |operation| {
                        operation
                            .summary("List a Park's Revisions")
                            .tag("Parks")
                            .unauthenticated()
                            .path::<api::parks::ParkPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid cursor or limit")
                            .response_with::<ErrorBody>(404, "No Park with that ID")
                    })
                    .operation(api::resorts::index, |operation| {
                        operation
                            .summary("List Resorts")
                            .tag("Resorts")
                            .unauthenticated()
                            .query::<api::resorts::ListResortsQuery>()
                            .response_with::<ResortPageResource>(200, "A page of Resorts")
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or country")
                    })
                    .operation(api::resorts::show, |operation| {
                        operation
                            .summary("Get a Resort")
                            .tag("Resorts")
                            .unauthenticated()
                            .path::<api::resorts::ResortPath>()
                            .response_with::<ResortDetailResource>(
                                200,
                                "The requested Resort and its Parks, Hotels and Districts",
                            )
                            .response_with::<ErrorBody>(400, "Not a Resort ID")
                            .response_with::<ErrorBody>(404, "No Resort with that ID")
                            .response_with::<api::resorts::ResortRemoved>(
                                410,
                                "The Resort was removed",
                            )
                    })
                    .operation(api::resorts::revisions, |operation| {
                        operation
                            .summary("List a Resort's Revisions")
                            .tag("Resorts")
                            .unauthenticated()
                            .path::<api::resorts::ResortPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid cursor or limit")
                            .response_with::<ErrorBody>(404, "No Resort with that ID")
                    })
                    .operation(api::hotels::index, |operation| {
                        operation
                            .summary("List Hotels")
                            .tag("Hotels")
                            .unauthenticated()
                            .query::<api::hotels::ListHotelsQuery>()
                            .response_with::<HotelPageResource>(200, "A page of Hotels")
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or Resort ID")
                    })
                    .operation(api::hotels::show, |operation| {
                        operation
                            .summary("Get a Hotel")
                            .tag("Hotels")
                            .unauthenticated()
                            .path::<api::hotels::HotelPath>()
                            .response_with::<HotelDetailResource>(200, "The requested Hotel")
                            .response_with::<ErrorBody>(400, "Not a Hotel ID")
                            .response_with::<ErrorBody>(404, "No Hotel with that ID")
                            .response_with::<api::hotels::HotelRemoved>(410, "The Hotel was removed")
                    })
                    .operation(api::hotels::revisions, |operation| {
                        operation
                            .summary("List a Hotel's Revisions")
                            .tag("Hotels")
                            .unauthenticated()
                            .path::<api::hotels::HotelPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid Hotel ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Hotel with that ID")
                    })
                    .operation(api::districts::index, |operation| {
                        operation
                            .summary("List Districts")
                            .tag("Districts")
                            .unauthenticated()
                            .query::<api::districts::ListDistrictsQuery>()
                            .response_with::<DistrictPageResource>(200, "A page of Districts")
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or Resort ID")
                    })
                    .operation(api::districts::show, |operation| {
                        operation
                            .summary("Get a District")
                            .tag("Districts")
                            .unauthenticated()
                            .path::<api::districts::DistrictPath>()
                            .response_with::<DistrictDetailResource>(200, "The requested District")
                            .response_with::<ErrorBody>(400, "Not a District ID")
                            .response_with::<ErrorBody>(404, "No District with that ID")
                            .response_with::<api::districts::DistrictRemoved>(410, "The District was removed")
                    })
                    .operation(api::districts::revisions, |operation| {
                        operation
                            .summary("List a District's Revisions")
                            .tag("Districts")
                            .unauthenticated()
                            .path::<api::districts::DistrictPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid District ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No District with that ID")
                    })
                    .operation(api::manufacturers::index, |operation| {
                        operation
                            .summary("List Manufacturers")
                            .tag("Manufacturers")
                            .unauthenticated()
                            .query::<api::manufacturers::ListManufacturersQuery>()
                            .response_with::<ManufacturerPageResource>(
                                200,
                                "A page of Manufacturers",
                            )
                            .response_with::<ErrorBody>(400, "Invalid cursor or limit")
                    })
                    .operation(api::manufacturers::show, |operation| {
                        operation
                            .summary("Get a Manufacturer")
                            .tag("Manufacturers")
                            .unauthenticated()
                            .path::<ManufacturerPath>()
                            .response_with::<ManufacturerResource>(
                                200,
                                "The requested Manufacturer",
                            )
                            .response_with::<ErrorBody>(400, "Not a Manufacturer ID")
                            .response_with::<ErrorBody>(404, "No Manufacturer with that ID")
                            .response_with::<api::manufacturers::ManufacturerRemoved>(
                                410,
                                "The Manufacturer was removed",
                            )
                    })
                    .operation(api::manufacturers::revisions, |operation| {
                        operation
                            .summary("List a Manufacturer's Revisions")
                            .tag("Manufacturers")
                            .unauthenticated()
                            .path::<ManufacturerPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Manufacturer with that ID")
                    })
                    .operation(api::operators::index, |operation| {
                        operation
                            .summary("List Operators")
                            .tag("Operators")
                            .unauthenticated()
                            .query::<api::operators::ListOperatorsQuery>()
                            .response_with::<OperatorPageResource>(200, "A page of Operators")
                            .response_with::<ErrorBody>(400, "Invalid cursor or limit")
                    })
                    .operation(api::operators::show, |operation| {
                        operation
                            .summary("Get an Operator")
                            .tag("Operators")
                            .unauthenticated()
                            .path::<OperatorPath>()
                            .response_with::<OperatorResource>(200, "The requested Operator")
                            .response_with::<ErrorBody>(400, "Not an Operator ID")
                            .response_with::<ErrorBody>(404, "No Operator with that ID")
                            .response_with::<api::operators::OperatorRemoved>(
                                410,
                                "The Operator was removed",
                            )
                    })
                    .operation(api::operators::revisions, |operation| {
                        operation
                            .summary("List an Operator's Revisions")
                            .tag("Operators")
                            .unauthenticated()
                            .path::<OperatorPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Operator with that ID")
                    })
                    .operation(api::ride_models::index, |operation| {
                        operation
                            .summary("List Ride Models")
                            .tag("Ride Models")
                            .unauthenticated()
                            .query::<api::ride_models::ListRideModelsQuery>()
                            .response_with::<RideModelPageResource>(200, "A page of Ride Models")
                            .response_with::<ErrorBody>(
                                400,
                                "Invalid Manufacturer ID, cursor or limit",
                            )
                    })
                    .operation(api::ride_models::show, |operation| {
                        operation
                            .summary("Get a Ride Model")
                            .tag("Ride Models")
                            .unauthenticated()
                            .path::<RideModelPath>()
                            .response_with::<RideModelResource>(200, "The requested Ride Model")
                            .response_with::<ErrorBody>(400, "Not a Ride Model ID")
                            .response_with::<ErrorBody>(404, "No Ride Model with that ID")
                            .response_with::<api::ride_models::RideModelRemoved>(
                                410,
                                "The Ride Model was removed",
                            )
                    })
                    .operation(api::ride_models::revisions, |operation| {
                        operation
                            .summary("List a Ride Model’s Revisions")
                            .tag("Ride Models")
                            .unauthenticated()
                            .path::<RideModelPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Ride Model with that ID")
                    })
                    .operation(api::rides::index, |operation| {
                        operation
                            .summary("List Rides")
                            .tag("Rides")
                            .unauthenticated()
                            .query::<api::rides::ListRidesQuery>()
                            .response_with::<RidePageResource>(200, "A page of Rides")
                            .response_with::<ErrorBody>(
                                400,
                                "Invalid cursor, limit, park or category",
                            )
                    })
                    .operation(api::rides::show, |operation| {
                        operation
                            .summary("Get a Ride")
                            .tag("Rides")
                            .unauthenticated()
                            .path::<RidePath>()
                            .response_with::<RideResource>(200, "The requested Ride")
                            .response_with::<ErrorBody>(400, "Not a Ride ID")
                            .response_with::<ErrorBody>(404, "No Ride with that ID")
                            .response_with::<api::rides::RideRemoved>(410, "The Ride was removed")
                    })
                    .operation(api::rides::revisions, |operation| {
                        operation
                            .summary("List a Ride's Revisions")
                            .tag("Rides")
                            .unauthenticated()
                            .path::<RidePath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Ride with that ID")
                    })
                    .operation(api::shows::index, |operation| {
                        operation
                            .summary("List Shows")
                            .tag("Shows")
                            .unauthenticated()
                            .query::<api::shows::ListShowsQuery>()
                            .response_with::<ShowPageResource>(200, "A page of Shows")
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or park")
                    })
                    .operation(api::shows::show, |operation| {
                        operation
                            .summary("Get a Show")
                            .tag("Shows")
                            .unauthenticated()
                            .path::<ShowPath>()
                            .response_with::<ShowResource>(200, "The requested Show")
                            .response_with::<ErrorBody>(400, "Not a Show ID")
                            .response_with::<ErrorBody>(404, "No Show with that ID")
                            .response_with::<api::shows::ShowRemoved>(410, "The Show was removed")
                    })
                    .operation(api::shows::revisions, |operation| {
                        operation
                            .summary("List a Show's Revisions")
                            .tag("Shows")
                            .unauthenticated()
                            .path::<ShowPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Show with that ID")
                    })
                    .operation(api::meet_and_greets::index, |operation| {
                        operation
                            .summary("List Meet & Greets")
                            .tag("Meet & Greets")
                            .unauthenticated()
                            .query::<api::meet_and_greets::ListMeetAndGreetsQuery>()
                            .response_with::<MeetAndGreetPageResource>(
                                200,
                                "A page of Meet & Greets",
                            )
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or park")
                    })
                    .operation(api::meet_and_greets::show, |operation| {
                        operation
                            .summary("Get a Meet & Greet")
                            .tag("Meet & Greets")
                            .unauthenticated()
                            .path::<MeetAndGreetPath>()
                            .response_with::<MeetAndGreetResource>(
                                200,
                                "The requested Meet & Greet",
                            )
                            .response_with::<ErrorBody>(400, "Not a Meet & Greet ID")
                            .response_with::<ErrorBody>(404, "No Meet & Greet with that ID")
                            .response_with::<api::meet_and_greets::MeetAndGreetRemoved>(
                                410,
                                "The Meet & Greet was removed",
                            )
                    })
                    .operation(api::meet_and_greets::revisions, |operation| {
                        operation
                            .summary("List a Meet & Greet's Revisions")
                            .tag("Meet & Greets")
                            .unauthenticated()
                            .path::<MeetAndGreetPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Meet & Greet with that ID")
                    })
                    .operation(api::walk_throughs::index, |operation| {
                        operation
                            .summary("List Walk-throughs")
                            .tag("Walk-throughs")
                            .unauthenticated()
                            .query::<api::walk_throughs::ListWalkThroughsQuery>()
                            .response_with::<WalkThroughPageResource>(
                                200,
                                "A page of Walk-throughs",
                            )
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or park")
                    })
                    .operation(api::walk_throughs::show, |operation| {
                        operation
                            .summary("Get a Walk-through")
                            .tag("Walk-throughs")
                            .unauthenticated()
                            .path::<WalkThroughPath>()
                            .response_with::<WalkThroughResource>(200, "The requested Walk-through")
                            .response_with::<ErrorBody>(400, "Not a Walk-through ID")
                            .response_with::<ErrorBody>(404, "No Walk-through with that ID")
                            .response_with::<api::walk_throughs::WalkThroughRemoved>(
                                410,
                                "The Walk-through was removed",
                            )
                    })
                    .operation(api::walk_throughs::revisions, |operation| {
                        operation
                            .summary("List a Walk-through's Revisions")
                            .tag("Walk-throughs")
                            .unauthenticated()
                            .path::<WalkThroughPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Walk-through with that ID")
                    })
                    .operation(api::restaurants::index, |operation| {
                        operation
                            .summary("List Restaurants")
                            .tag("Restaurants")
                            .unauthenticated()
                            .query::<api::restaurants::ListRestaurantsQuery>()
                            .response_with::<RestaurantPageResource>(200, "A page of Restaurants")
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or park")
                    })
                    .operation(api::restaurants::show, |operation| {
                        operation
                            .summary("Get a Restaurant")
                            .tag("Restaurants")
                            .unauthenticated()
                            .path::<RestaurantPath>()
                            .response_with::<RestaurantResource>(200, "The requested Restaurant")
                            .response_with::<ErrorBody>(400, "Not a Restaurant ID")
                            .response_with::<ErrorBody>(404, "No Restaurant with that ID")
                            .response_with::<api::restaurants::RestaurantRemoved>(
                                410,
                                "The Restaurant was removed",
                            )
                    })
                    .operation(api::restaurants::revisions, |operation| {
                        operation
                            .summary("List a Restaurant's Revisions")
                            .tag("Restaurants")
                            .unauthenticated()
                            .path::<RestaurantPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Restaurant with that ID")
                    })
                    .operation(api::shops::index, |operation| {
                        operation
                            .summary("List Shops")
                            .tag("Shops")
                            .unauthenticated()
                            .query::<api::shops::ListShopsQuery>()
                            .response_with::<ShopPageResource>(200, "A page of Shops")
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or park")
                    })
                    .operation(api::shops::show, |operation| {
                        operation
                            .summary("Get a Shop")
                            .tag("Shops")
                            .unauthenticated()
                            .path::<ShopPath>()
                            .response_with::<ShopResource>(200, "The requested Shop")
                            .response_with::<ErrorBody>(400, "Not a Shop ID")
                            .response_with::<ErrorBody>(404, "No Shop with that ID")
                            .response_with::<api::shops::ShopRemoved>(410, "The Shop was removed")
                    })
                    .operation(api::shops::revisions, |operation| {
                        operation
                            .summary("List a Shop's Revisions")
                            .tag("Shops")
                            .unauthenticated()
                            .path::<ShopPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Shop with that ID")
                    })
                    .operation(api::events::index, |operation| {
                        operation
                            .summary("List Events")
                            .tag("Events")
                            .unauthenticated()
                            .query::<api::events::ListEventsQuery>()
                            .response_with::<EventPageResource>(200, "A page of Events")
                            .response_with::<ErrorBody>(
                                400,
                                "Invalid cursor, limit, park or season",
                            )
                    })
                    .operation(api::events::show, |operation| {
                        operation
                            .summary("Get an Event")
                            .tag("Events")
                            .unauthenticated()
                            .path::<EventPath>()
                            .response_with::<EventResource>(200, "The requested Event")
                            .response_with::<ErrorBody>(400, "Not an Event ID")
                            .response_with::<ErrorBody>(404, "No Event with that ID")
                            .response_with::<api::events::EventRemoved>(
                                410,
                                "The Event was removed",
                            )
                    })
                    .operation(api::events::revisions, |operation| {
                        operation
                            .summary("List an Event's Revisions")
                            .tag("Events")
                            .unauthenticated()
                            .path::<EventPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid ID, cursor or limit")
                            .response_with::<ErrorBody>(404, "No Event with that ID")
                    })
                    .operation(api::contributors::show, |operation| {
                        operation
                            .summary("Get a Contributor's profile")
                            .tag("Contributors")
                            .unauthenticated()
                            .path::<ContributorPath>()
                            .response_with::<ContributorProfile>(200, "The requested Contributor")
                            .response_with::<ErrorBody>(404, "No Contributor with that username")
                    })
                    .operation(api::contributors::revisions, |operation| {
                        operation
                            .summary("List a Contributor's Revisions")
                            .tag("Contributors")
                            .unauthenticated()
                            .path::<ContributorPath>()
                            .query::<api::RevisionQuery>()
                            .response_with::<RevisionPage>(200, "A page of Revisions")
                            .response_with::<ErrorBody>(400, "Invalid cursor or limit")
                            .response_with::<ErrorBody>(404, "No Contributor with that username")
                    }),
            );
        })
        .with_config(|config, env| {
            config.cors.exposed_headers.extend([
                HeaderName::from_static("x-ratelimit-limit"),
                HeaderName::from_static("x-ratelimit-remaining"),
                HeaderName::from_static("x-ratelimit-reset"),
                RETRY_AFTER,
            ]);
            let app_url =
                reqwest::Url::parse(&config.app.url).expect("APP_URL must be a valid URL");
            let host = app_url.host_str().expect("APP_URL must have a host");
            let rp_id: String = env.get("PASSKEY_RP_ID").unwrap_or_else(|| host.to_owned());
            assert!(
                host.eq_ignore_ascii_case(&rp_id),
                "PASSKEY_RP_ID must match APP_URL's host"
            );
            let passkeys = config.section_mut::<PasskeysConfig>();
            passkeys.relying_party_id = Some(rp_id);
            passkeys.throttle = Some(format!("throttle:{PASSKEY_ATTEMPTS_PER_MINUTE},1"));
            let trusted = match env.get::<String>("TRUSTED_PROXIES") {
                Some(proxies) => proxies
                    .split(',')
                    .map(str::trim)
                    .filter(|proxy| !proxy.is_empty())
                    .map(str::to_owned)
                    .collect(),
                None if matches!(config.app.env.as_str(), "testing" | "e2e") => {
                    vec!["127.0.0.1".into(), "::1".into()]
                }
                None => Vec::new(),
            };
            config.set(ProxiesConfig { trusted });
            config.set(ApiRateLimitConfig {
                requests_per_minute: env
                    .get("API_REQUESTS_PER_MINUTE")
                    .unwrap_or(std::num::NonZeroU32::new(60).unwrap()),
            });
            config.set(AccountsConfig {
                signups_open: env.get::<String>("SIGNUPS_OPEN").as_deref() == Some("true"),
            });
            config.set(ReviewConfig {
                threshold: env
                    .get::<String>("REVIEW_THRESHOLD")
                    .as_deref()
                    .unwrap_or("10")
                    .parse()
                    .ok()
                    .filter(|value| *value > 0),
            });
            config
                .section_mut::<laravel_openapi::OpenApiConfig>()
                .api_path = laravel_openapi::ApiPath::new("api/v1");
            config.set(SmtpConfig {
                host: env.get("MAIL_HOST").unwrap_or_else(|| "127.0.0.1".into()),
                port: env.get("MAIL_PORT").unwrap_or(1025),
                username: env.get("MAIL_USERNAME"),
                password: env.get("MAIL_PASSWORD"),
                encryption: env.get("MAIL_ENCRYPTION").unwrap_or_else(|| "none".into()),
            });
            config.mail.add_mailer("smtp", MailerConfig::custom("smtp"));
        })
        .with_services(|app| {
            app.mail().extend("smtp", async |app, _| {
                SmtpTransport::new(app.config().section::<SmtpConfig>())
            });
        })
        // See ADR 0026.
        .with_head(|head, _| {
            head.defaults(
                Head::new()
                    .title(NAME)
                    .title_template(format!("%s · {NAME}"))
                    .description(DESCRIPTION)
                    .og_type(OgType::Website)
                    .canonical(),
            );
        })
        .with_routing(|routing, config| {
            let development = !config.app.env.is_production();
            routing
                .web(move |route| routes::web::routes(route, development))
                .api(routes::api::routes);
        })
        .with_middleware(|middleware, config| {
            middleware.trust_proxies(&config.section::<ProxiesConfig>().trusted);
            // Wrap 429s in CORS and run before the router can return 405.
            middleware.append(throttle_public_api);
            middleware
                .remove::<TrimStrings>()
                .remove::<ConvertEmptyStringsToNull>();
            middleware.web(|web| {
                web.append(TrimStrings::default());
                web.append(ConvertEmptyStringsToNull::default());
                web.append(check_session_version);
                web.append(inertia::middleware(HandleInertiaRequests));
            });
            middleware.api(|api| {
                api.append(TrimStrings::default());
                api.append(ConvertEmptyStringsToNull::default());
                api.append(read_only_database);
            });
        })
        .with_errors(|errors, _| {
            errors.render(render_rate_limit);
        })
}

pub fn create() -> Application {
    configure().create()
}
