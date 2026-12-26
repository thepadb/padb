use laravel::axum::extract::Query;
use laravel::http::Json;
use laravel::routing::Params;
use laravel::str::Uuid;
use serde::Deserialize;

use crate::http::resources::event::{BrowseEventPage, browse_events};
use crate::http::resources::meet_and_greet::{BrowseMeetAndGreetPage, browse_meet_and_greets};
use crate::http::resources::park::{BrowseParkPage, browse_parks};
use crate::http::resources::restaurant::{BrowseRestaurantPage, browse_restaurants};
use crate::http::resources::ride::{BrowseRidePage, browse_rides};
use crate::http::resources::shop::{BrowseShopPage, browse_shops};
use crate::http::resources::show::{BrowseShowPage, browse_shows};
use crate::http::resources::walk_through::{BrowseWalkThroughPage, browse_walk_throughs};
use crate::models::Country;

#[derive(Deserialize)]
pub struct BrowseParksQuery {
    country: Option<Country>,
    after: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct BrowseQuery {
    after: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct BrowseParkPath {
    park: Uuid,
}

pub async fn parks(Query(query): Query<BrowseParksQuery>) -> laravel::Result<Json<BrowseParkPage>> {
    Ok(Json(
        browse_parks(query.country.as_ref().map(Country::as_str), query.after).await?,
    ))
}

pub async fn rides(
    Params(path): Params<BrowseParkPath>,
    Query(query): Query<BrowseQuery>,
) -> laravel::Result<Json<BrowseRidePage>> {
    Ok(Json(browse_rides(path.park, query.after).await?))
}

pub async fn shows(
    Params(path): Params<BrowseParkPath>,
    Query(query): Query<BrowseQuery>,
) -> laravel::Result<Json<BrowseShowPage>> {
    Ok(Json(browse_shows(path.park, query.after).await?))
}

pub async fn walk_throughs(
    Params(path): Params<BrowseParkPath>,
    Query(query): Query<BrowseQuery>,
) -> laravel::Result<Json<BrowseWalkThroughPage>> {
    Ok(Json(browse_walk_throughs(path.park, query.after).await?))
}

pub async fn restaurants(
    Params(path): Params<BrowseParkPath>,
    Query(query): Query<BrowseQuery>,
) -> laravel::Result<Json<BrowseRestaurantPage>> {
    Ok(Json(browse_restaurants(path.park, query.after).await?))
}

pub async fn shops(
    Params(path): Params<BrowseParkPath>,
    Query(query): Query<BrowseQuery>,
) -> laravel::Result<Json<BrowseShopPage>> {
    Ok(Json(browse_shops(path.park, query.after).await?))
}

pub async fn events(
    Params(path): Params<BrowseParkPath>,
    Query(query): Query<BrowseQuery>,
) -> laravel::Result<Json<BrowseEventPage>> {
    Ok(Json(browse_events(path.park, query.after).await?))
}

pub async fn meet_and_greets(
    Params(path): Params<BrowseParkPath>,
    Query(query): Query<BrowseQuery>,
) -> laravel::Result<Json<BrowseMeetAndGreetPage>> {
    Ok(Json(browse_meet_and_greets(path.park, query.after).await?))
}
