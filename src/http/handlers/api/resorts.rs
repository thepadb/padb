//! Public read-only Resort API handlers. See ADR 0014, ADR 0020, ADR 0025.

use std::collections::HashSet;

use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{IntoResponse, Json, Request, Response, StatusCode};
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    ApiResult, RevisionQuery, bad_request, default_limit, not_found, paging, revision_paging,
};
use crate::http::resources::resort::{ResortPageResource, list_resorts, load_resort};
use crate::http::resources::{RevisionPage, RevisionScope, list_revisions, record_removed_at};
use crate::models::resort::Resort;
use crate::models::{Country, RecordType};

/// Query parameters for `GET /api/v1/resorts`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListResortsQuery {
    /// Cursor from the previous page's `next` field (UUIDv7).
    pub after: Option<String>,
    /// Maximum number of Resorts to return (1 to 100, default 50).
    #[schemars(with = "Option<u64>", default = "default_limit")]
    #[schemars(range(min = 1, max = 100))]
    pub limit: Option<String>,
    /// Filter by officially assigned ISO 3166-1 alpha-2 country code.
    #[schemars(with = "Option<Country>")]
    pub country: Option<String>,
}

/// Path parameters for `GET /api/v1/resorts/{resort}`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ResortPath {
    /// UUIDv7 identifier of the Resort.
    pub resort: String,
}

#[derive(Serialize, JsonSchema)]
pub struct ResortRemoved {
    error: &'static str,
    removed_at: String,
}

/// List Resorts, oldest first, with cursor pagination and optional Country filter.
pub async fn index(
    query: Result<RawQuery<ListResortsQuery>, QueryRejection>,
    request: Request,
) -> laravel::Result<ApiResult<ResortPageResource>> {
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
    let RawQuery(params) = match query {
        Ok(query) => query,
        Err(error) => return Ok(Err(bad_request(error.body_text()))),
    };
    let (after, limit) = match paging(params.after, params.limit) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };

    let country = match params.country {
        None => None,
        Some(code) => match Country::try_from(code) {
            Ok(country) => Some(country),
            Err(message) => return Ok(Err(bad_request(message))),
        },
    };

    let page = list_resorts(after, limit, country.as_ref()).await?;
    Ok(Ok(Json(page)))
}

/// Read a single Resort by its UUIDv7 identifier.
pub async fn show(Params(path): Params<ResortPath>) -> laravel::Result<Response> {
    let Ok(id) = Uuid::parse_str(&path.resort) else {
        return Ok(bad_request(format!("{:?} is not a Resort ID", path.resort)).into_response());
    };
    let current = match Resort::find(id).await? {
        Some(resort) => load_resort(resort).await?,
        None => None,
    };
    let Some(resort) = current else {
        if let Some(removed_at) = record_removed_at(RecordType::Resort, id).await? {
            return Ok((
                StatusCode::GONE,
                Json(ResortRemoved {
                    error: "This Resort was removed.",
                    removed_at,
                }),
            )
                .into_response());
        }
        return Ok(not_found("Resort not found").into_response());
    };
    Ok(Json(resort).into_response())
}

/// List a Resort's Revisions, newest first, without exposing their contents.
pub async fn revisions(
    Params(path): Params<ResortPath>,
    query: Result<RawQuery<RevisionQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RevisionPage>> {
    let (after, limit) = match revision_paging(query) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(id) = Uuid::parse_str(&path.resort) else {
        return Ok(Err(bad_request(format!(
            "{:?} is not a Resort ID",
            path.resort
        ))));
    };
    if Resort::find(id).await?.is_none()
        && record_removed_at(RecordType::Resort, id).await?.is_none()
    {
        return Ok(Err(not_found("Resort not found")));
    }
    Ok(Ok(Json(
        list_revisions(RevisionScope::Record(RecordType::Resort, id), after, limit).await?,
    )))
}
