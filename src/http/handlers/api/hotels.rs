//! Public read-only Hotel API handlers. See ADR 0014, ADR 0020, ADR 0025.

use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    ApiResult, RevisionQuery, bad_request, default_limit, not_found, paging, revision_paging,
};
use crate::http::resources::hotel::{
    HotelDetailResource, HotelPageResource, list_hotels, load_hotel,
};
use crate::http::resources::simple_placed::OwnedBusinesses;
use crate::http::resources::{RevisionPage, RevisionScope, list_revisions, record_removed_at};
use crate::models::RecordType;
use crate::models::hotel::Hotel;
use crate::models::placed::{Owner, OwnerKind};

/// Query parameters for `GET /api/v1/hotels`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListHotelsQuery {
    /// Cursor from the previous page's `next` field (UUIDv7).
    pub after: Option<String>,
    /// Maximum number of Hotels to return (1 to 100, default 50).
    #[schemars(with = "Option<u64>", default = "default_limit")]
    #[schemars(range(min = 1, max = 100))]
    pub limit: Option<String>,
    /// Only return Hotels belonging to this Resort (UUIDv7).
    pub resort: Option<String>,
}

/// Path parameters for `GET /api/v1/hotels/{hotel}`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct HotelPath {
    /// UUIDv7 identifier of the Hotel.
    pub hotel: String,
}

#[derive(Serialize, JsonSchema)]
pub struct HotelRemoved {
    error: &'static str,
    removed_at: String,
}

/// List Hotels, oldest first, with cursor pagination and optional Resort filter.
pub async fn index(
    query: Result<RawQuery<ListHotelsQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<HotelPageResource>> {
    let RawQuery(params) = match query {
        Ok(params) => params,
        Err(error) => return Ok(Err(bad_request(error.body_text()))),
    };
    let (after, limit) = match paging(params.after, params.limit) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let resort = if let Some(raw) = params.resort {
        let Ok(resort) = Uuid::parse_str(&raw) else {
            return Ok(Err(bad_request(format!("{raw:?} is not a Resort ID"))));
        };
        Some(resort)
    } else {
        None
    };
    let page = list_hotels(after, limit, resort).await?;
    Ok(Ok(Json(page)))
}

/// Read a single Hotel by its UUIDv7 identifier.
pub async fn show(Params(path): Params<HotelPath>) -> laravel::Result<Response> {
    let Ok(id) = Uuid::parse_str(&path.hotel) else {
        return Ok(bad_request(format!("{:?} is not a Hotel ID", path.hotel)).into_response());
    };
    let current = match Hotel::find(id).await? {
        Some(hotel) => load_hotel(hotel).await?,
        None => None,
    };
    let Some(hotel) = current else {
        if let Some(removed_at) = record_removed_at(RecordType::Hotel, id).await? {
            return Ok((
                StatusCode::GONE,
                Json(HotelRemoved {
                    error: "This Hotel was removed.",
                    removed_at,
                }),
            )
                .into_response());
        }
        return Ok(not_found("Hotel not found").into_response());
    };
    Ok(Json(HotelDetailResource {
        hotel,
        businesses: OwnedBusinesses::load(Owner {
            kind: OwnerKind::Hotel,
            id,
        })
        .await?,
    })
    .into_response())
}

/// List a Hotel's Revisions, newest first, without exposing their contents.
pub async fn revisions(
    Params(path): Params<HotelPath>,
    query: Result<RawQuery<RevisionQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RevisionPage>> {
    let (after, limit) = match revision_paging(query) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(id) = Uuid::parse_str(&path.hotel) else {
        return Ok(Err(bad_request(format!(
            "{:?} is not a Hotel ID",
            path.hotel
        ))));
    };
    if Hotel::find(id).await?.is_none() && record_removed_at(RecordType::Hotel, id).await?.is_none()
    {
        return Ok(Err(not_found("Hotel not found")));
    }
    Ok(Ok(Json(
        list_revisions(RevisionScope::Record(RecordType::Hotel, id), after, limit).await?,
    )))
}
