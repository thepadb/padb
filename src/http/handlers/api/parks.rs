//! Public read-only Park API handlers. See ADR 0014, ADR 0020, ADR 0025.

use std::collections::HashSet;

use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{IntoResponse, Json, Query, Request, Response, StatusCode};
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{ApiResult, RevisionParams, bad_request, default_limit, not_found, revision_paging};
use crate::http::resources::{
    DEFAULT_LIMIT, MAX_LIMIT, ParkPageResource, RevisionPage, RevisionScope, find_park, list_parks,
    list_revisions, park_removed_at,
};
use crate::models::{Country, Park};

#[laravel::query]
pub struct ListParksParams {
    pub after: Option<String>,
    pub limit: Option<String>,
    pub country: Option<String>,
}

/// Query parameters for `GET /api/v1/parks`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListParksQuery {
    /// Cursor from the previous page's `next` field (UUIDv7).
    pub after: Option<String>,
    /// Maximum number of Parks to return (1 to 100, default 50).
    #[schemars(range(min = 1, max = 100))]
    #[serde(default = "default_limit")]
    pub limit: Option<u64>,
    /// Filter by officially assigned ISO 3166-1 alpha-2 country code.
    pub country: Option<Country>,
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
    Query(params): Query<ListParksParams>,
    request: Request,
) -> laravel::Result<ApiResult<ParkPageResource>> {
    if let Some(raw_query) = request.uri().query() {
        let mut seen = HashSet::new();
        for pair in raw_query.split('&').filter(|part| !part.is_empty()) {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            if !seen.insert(key) {
                return Ok(Err(bad_request(format!("repeated parameter {key:?}"))));
            }
            if matches!(key, "after" | "limit" | "country") && value.is_empty() {
                return Ok(Err(bad_request(format!("{key} must not be blank"))));
            }
        }
    }
    let after = match params.after {
        None => None,
        Some(cursor) => match Uuid::parse_str(&cursor) {
            Ok(id) => Some(id),
            Err(_) => return Ok(Err(bad_request(format!("{cursor:?} is not a cursor")))),
        },
    };

    let limit = match params.limit {
        None => DEFAULT_LIMIT,
        Some(raw) => match raw
            .parse::<u64>()
            .ok()
            .filter(|n| (1..=MAX_LIMIT).contains(n))
        {
            Some(n) => n,
            None => {
                return Ok(Err(bad_request(format!(
                    "limit must be a whole number from 1 to {MAX_LIMIT}, not {raw:?}"
                ))));
            }
        },
    };

    let country = match params.country {
        None => None,
        Some(code) => match Country::try_from(code) {
            Ok(country) => Some(country),
            Err(message) => return Ok(Err(bad_request(message))),
        },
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
        if let Some(removed_at) = park_removed_at(id).await? {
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
    query: Result<RawQuery<RevisionParams>, QueryRejection>,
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
    if Park::find(id).await?.is_none() && park_removed_at(id).await?.is_none() {
        return Ok(Err(not_found("Park not found")));
    }
    Ok(Ok(Json(
        list_revisions(RevisionScope::Park(id), after, limit).await?,
    )))
}
