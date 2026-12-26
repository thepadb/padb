use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::handlers::ride_models::RideModelPath;
use crate::http::resources::ride_model::{
    RideModelPageResource, current_ride_model, list_ride_models,
};
use crate::http::resources::{RevisionPage, RevisionScope, list_revisions, record_removed_at};
use crate::models::{RecordType, RideModel};

use super::{
    ApiResult, RevisionQuery, bad_request, default_limit, not_found, paging, revision_paging,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListRideModelsQuery {
    /// Cursor from the previous page's `next` field.
    pub after: Option<String>,
    /// Maximum number of Ride Models to return (1 to 100, default 50).
    #[schemars(
        with = "Option<u64>",
        range(min = 1, max = 100),
        default = "default_limit"
    )]
    pub limit: Option<String>,
    /// Filter Ride Models by Manufacturer UUIDv7.
    pub manufacturer: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct RideModelRemoved {
    error: &'static str,
    removed_at: String,
}

pub async fn index(
    query: Result<RawQuery<ListRideModelsQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RideModelPageResource>> {
    let RawQuery(query) = match query {
        Ok(query) => query,
        Err(error) => return Ok(Err(bad_request(error.body_text()))),
    };
    let (after, limit) = match paging(query.after, query.limit) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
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
    Ok(Ok(Json(
        list_ride_models(after, limit, manufacturer).await?,
    )))
}

pub async fn show(Params(path): Params<RideModelPath>) -> laravel::Result<Response> {
    let Ok(id) = Uuid::parse_str(&path.ride_model) else {
        return Ok(
            bad_request(format!("{:?} is not a Ride Model ID", path.ride_model)).into_response(),
        );
    };
    if let Some((ride_model, _)) = current_ride_model(id).await? {
        return Ok(Json(ride_model).into_response());
    }
    if let Some(removed_at) = record_removed_at(RecordType::RideModel, id).await? {
        return Ok((
            StatusCode::GONE,
            Json(RideModelRemoved {
                error: "This Ride Model was removed.",
                removed_at,
            }),
        )
            .into_response());
    }
    Ok(not_found("Ride Model not found").into_response())
}

pub async fn revisions(
    Params(path): Params<RideModelPath>,
    query: Result<RawQuery<RevisionQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RevisionPage>> {
    let (after, limit) = match revision_paging(query) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(id) = Uuid::parse_str(&path.ride_model) else {
        return Ok(Err(bad_request(format!(
            "{:?} is not a Ride Model ID",
            path.ride_model
        ))));
    };
    if RideModel::find(id).await?.is_none()
        && record_removed_at(RecordType::RideModel, id)
            .await?
            .is_none()
    {
        return Ok(Err(not_found("Ride Model not found")));
    }
    Ok(Ok(Json(
        list_revisions(
            RevisionScope::Record(RecordType::RideModel, id),
            after,
            limit,
        )
        .await?,
    )))
}
