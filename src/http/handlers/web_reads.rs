use laravel::axum::extract::{Query, rejection::QueryRejection};
use laravel::http::Request;
use laravel::routing::Params;

use super::api::{self, ApiResult, RevisionQuery};
use crate::http::resources::{
    ParkPageResource, RevisionPage, destination::DestinationPageResource,
    manufacturer::ManufacturerPageResource, operator::OperatorPageResource,
    ride_model::RideModelPageResource,
};

type PageQuery<T> = Result<Query<T>, QueryRejection>;

macro_rules! web_read {
    ($name:ident, $handler:path, $result:ty, $($arg:ident: $arg_type:ty),+) => {
        pub async fn $name($($arg: $arg_type),+) -> laravel::Result<ApiResult<$result>> {
            $handler($($arg),+).await
        }
    };
}

web_read!(destinations, api::destinations::index, DestinationPageResource, query: PageQuery<api::destinations::ListDestinationsQuery>, request: Request);
web_read!(manufacturers, api::manufacturers::index, ManufacturerPageResource, query: PageQuery<api::manufacturers::ListManufacturersQuery>);
web_read!(operators, api::operators::index, OperatorPageResource, query: PageQuery<api::operators::ListOperatorsQuery>);
web_read!(parks, api::parks::index, ParkPageResource, query: PageQuery<api::parks::ListParksQuery>, request: Request);
web_read!(ride_models, api::ride_models::index, RideModelPageResource, query: PageQuery<api::ride_models::ListRideModelsQuery>);

macro_rules! revision_reads {
    ($($name:ident => $record:ident, $path:ty;)*) => {
        $(web_read!(
            $name, api::$record::revisions, RevisionPage,
            path: Params<$path>, query: PageQuery<RevisionQuery>
        );)*
    };
}

revision_reads! {
    contributor_revisions => contributors, super::contributors::ContributorPath;
    district_revisions => districts, api::districts::DistrictPath;
    event_revisions => events, super::events::EventPath;
    hotel_revisions => hotels, api::hotels::HotelPath;
    manufacturer_revisions => manufacturers, super::manufacturers::ManufacturerPath;
    meet_and_greet_revisions => meet_and_greets, api::meet_and_greets::MeetAndGreetPath;
    operator_revisions => operators, super::operators::OperatorPath;
    park_revisions => parks, api::parks::ParkPath;
    resort_revisions => resorts, api::resorts::ResortPath;
    restaurant_revisions => restaurants, api::restaurants::RestaurantPath;
    ride_model_revisions => ride_models, super::ride_models::RideModelPath;
    ride_revisions => rides, super::rides::RidePath;
    shop_revisions => shops, api::shops::ShopPath;
    show_revisions => shows, api::shows::ShowPath;
    walk_through_revisions => walk_throughs, api::walk_throughs::WalkThroughPath;
}
