//! Public read-only Park API handlers. See ADR 0014, ADR 0020, ADR 0025.

use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{IntoResponse, Json, Request, Response, StatusCode};
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    ApiResult, RevisionQuery, bad_request, country_paging, default_limit, not_found,
    revision_paging,
};
use crate::http::resources::{
    ParkPageResource, RevisionPage, RevisionScope, find_park, list_parks, list_revisions,
    record_removed_at,
};
use crate::models::{Country, Park, RecordType};

/// Query parameters for `GET /api/v1/parks`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListParksQuery {
    /// Cursor from the previous page's `next` field (UUIDv7).
    pub after: Option<String>,
    /// Maximum number of Parks to return (1 to 100, default 50).
    #[schemars(with = "Option<u64>", default = "default_limit")]
    #[schemars(range(min = 1, max = 100))]
    pub limit: Option<String>,
    /// Filter by country code: ISO 3166-1 alpha-2, or ISO 3166-2 for the countries of the UK (`GB-ENG`, `GB-NIR`, `GB-SCT`, `GB-WLS`).
    #[schemars(with = "Option<Country>")]
    pub country: Option<String>,
}

/// Path parameters for `GET /api/v1/parks/{park}`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ParkPath {
    /// UUIDv7 identifier of the Park.
    pub park: String,
}

#[derive(Serialize, JsonSchema)]
pub struct ParkRemoved {
    error: &'static str,
    removed_at: String,
}

/// List Parks, oldest first, with cursor pagination and optional Country filter.
pub async fn index(
    query: Result<RawQuery<ListParksQuery>, QueryRejection>,
    request: Request,
) -> laravel::Result<ApiResult<ParkPageResource>> {
    let (after, limit, country) = match country_paging(query, &request, |params| {
        (params.after, params.limit, params.country)
    }) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };

    let page = list_parks(after, limit, country.as_ref()).await?;
    Ok(Ok(Json(page)))
}

/// Read a single Park by its UUIDv7 identifier.
pub async fn show(Params(path): Params<ParkPath>) -> laravel::Result<Response> {
    let Ok(id) = Uuid::parse_str(&path.park) else {
        return Ok(bad_request(format!("{:?} is not a Park ID", path.park)).into_response());
    };
    let Some(park) = find_park(id).await? else {
        if let Some(removed_at) = record_removed_at(RecordType::Park, id).await? {
            return Ok((
                StatusCode::GONE,
                Json(ParkRemoved {
                    error: "This Park was removed.",
                    removed_at,
                }),
            )
                .into_response());
        }
        return Ok(not_found("Park not found").into_response());
    };
    Ok(Json(park).into_response())
}

/// List a Park's Revisions, newest first, without exposing their contents.
pub async fn revisions(
    Params(path): Params<ParkPath>,
    query: Result<RawQuery<RevisionQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RevisionPage>> {
    let (after, limit) = match revision_paging(query) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(id) = Uuid::parse_str(&path.park) else {
        return Ok(Err(bad_request(format!(
            "{:?} is not a Park ID",
            path.park
        ))));
    };
    if Park::find(id).await?.is_none() && record_removed_at(RecordType::Park, id).await?.is_none() {
        return Ok(Err(not_found("Park not found")));
    }
    Ok(Ok(Json(
        list_revisions(RevisionScope::Record(RecordType::Park, id), after, limit).await?,
    )))
}
