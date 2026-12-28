use laravel::axum::extract::Query;
use laravel::http::Json;
use laravel::routing::Params;
use laravel::str::Uuid;
use serde::Deserialize;

use crate::http::resources::park::{BrowseParkPage, browse_parks};
use crate::http::resources::ride::{BrowseRidePage, browse_rides};
use crate::http::resources::show::{BrowseShowPage, browse_shows};

#[derive(Deserialize)]
pub struct BrowseQuery {
    after: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct BrowseParkPath {
    park: Uuid,
}

pub async fn parks(Query(query): Query<BrowseQuery>) -> laravel::Result<Json<BrowseParkPage>> {
    Ok(Json(browse_parks(query.after).await?))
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
