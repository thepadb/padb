use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::handlers::rides::RidePath;
use crate::http::resources::ride::{RidePageResource, current_ride, list_rides};
use crate::http::resources::{RevisionPage, RevisionScope, list_revisions, record_removed_at};
use crate::models::{Category, RecordType, Ride};

use super::{
    ApiResult, RevisionQuery, bad_request, default_limit, not_found, paging, revision_paging,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListRidesQuery {
    /// Cursor from the previous page's `next` field.
    pub after: Option<String>,
    /// Maximum number of Rides to return (1 to 100, default 50).
    #[schemars(
        with = "Option<u64>",
        range(min = 1, max = 100),
        default = "default_limit"
    )]
    pub limit: Option<String>,
    /// Filter Rides by Park UUIDv7.
    pub park: Option<String>,
    /// Filter Rides by Manufacturer UUIDv7.
    pub manufacturer: Option<String>,
    /// Filter Rides by Ride Model UUIDv7.
    pub ride_model: Option<String>,
    /// Filter Rides by Category.
    #[schemars(with = "Option<Category>")]
    pub category: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct RideRemoved {
    error: &'static str,
    removed_at: String,
}

pub async fn index(
    query: Result<RawQuery<ListRidesQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RidePageResource>> {
    let RawQuery(query) = match query {
        Ok(query) => query,
        Err(error) => return Ok(Err(bad_request(error.body_text()))),
    };
    let (after, limit) = match paging(query.after, query.limit) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let park = match query.park {
        None => None,
        Some(raw) => match Uuid::parse_str(&raw) {
            Ok(id) => Some(id),
            Err(_) => return Ok(Err(bad_request(format!("{raw:?} is not a Park ID")))),
        },
    };
    let category = match query.category {
        None => None,
        Some(raw) => match Category::parse(&raw) {
            Some(category) => Some(category),
            None => return Ok(Err(bad_request(format!("{raw:?} is not a Category")))),
        },
    };
    let manufacturer = match query.manufacturer {
        None => None,
        Some(raw) => match Uuid::parse_str(&raw) {
            Ok(id) => Some(id),
            Err(_) => {
                return Ok(Err(bad_request(format!(
                    "{raw:?} is not a Manufacturer ID"
                ))));
            }
        },
    };
    let ride_model = match query.ride_model {
        None => None,
        Some(raw) => match Uuid::parse_str(&raw) {
            Ok(id) => Some(id),
            Err(_) => return Ok(Err(bad_request(format!("{raw:?} is not a Ride Model ID")))),
        },
    };
    Ok(Ok(Json(
        list_rides(after, limit, park, category, manufacturer, ride_model).await?,
    )))
}

pub async fn show(Params(path): Params<RidePath>) -> laravel::Result<Response> {
    let Ok(id) = Uuid::parse_str(&path.ride) else {
        return Ok(bad_request(format!("{:?} is not a Ride ID", path.ride)).into_response());
    };
    if let Some((ride, _)) = current_ride(id).await? {
        return Ok(Json(ride).into_response());
    }
    if let Some(removed_at) = record_removed_at(RecordType::Ride, id).await? {
        return Ok((
            StatusCode::GONE,
            Json(RideRemoved {
                error: "This Ride was removed.",
                removed_at,
            }),
        )
            .into_response());
    }
    Ok(not_found("Ride not found").into_response())
}

pub async fn revisions(
    Params(path): Params<RidePath>,
    query: Result<RawQuery<RevisionQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RevisionPage>> {
    let (after, limit) = match revision_paging(query) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(id) = Uuid::parse_str(&path.ride) else {
        return Ok(Err(bad_request(format!(
            "{:?} is not a Ride ID",
            path.ride
        ))));
    };
    if Ride::find(id).await?.is_none() && record_removed_at(RecordType::Ride, id).await?.is_none() {
        return Ok(Err(not_found("Ride not found")));
    }
    Ok(Ok(Json(
        list_revisions(RevisionScope::Record(RecordType::Ride, id), after, limit).await?,
    )))
}
