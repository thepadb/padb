//! Public read-only District API handlers. See ADR 0014, ADR 0020, ADR 0025.

use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    ApiResult, RevisionQuery, bad_request, default_limit, not_found, paging, revision_paging,
};
use crate::http::resources::district::{
    DistrictDetailResource, DistrictPageResource, list_districts, load_district,
};
use crate::http::resources::simple_placed::OwnedBusinesses;
use crate::http::resources::{RevisionPage, RevisionScope, list_revisions, record_removed_at};
use crate::models::RecordType;
use crate::models::district::District;
use crate::models::placed::{Owner, OwnerKind};

/// Query parameters for `GET /api/v1/districts`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListDistrictsQuery {
    /// Cursor from the previous page's `next` field (UUIDv7).
    pub after: Option<String>,
    /// Maximum number of Districts to return (1 to 100, default 50).
    #[schemars(with = "Option<u64>", default = "default_limit")]
    #[schemars(range(min = 1, max = 100))]
    pub limit: Option<String>,
    /// Only return Districts belonging to this Resort (UUIDv7).
    pub resort: Option<String>,
}

/// Path parameters for `GET /api/v1/districts/{district}`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct DistrictPath {
    /// UUIDv7 identifier of the District.
    pub district: String,
}

#[derive(Serialize, JsonSchema)]
pub struct DistrictRemoved {
    error: &'static str,
    removed_at: String,
}

/// List Districts, oldest first, with cursor pagination and optional Resort filter.
pub async fn index(
    query: Result<RawQuery<ListDistrictsQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<DistrictPageResource>> {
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
    let page = list_districts(after, limit, resort).await?;
    Ok(Ok(Json(page)))
}

/// Read a single District by its UUIDv7 identifier.
pub async fn show(Params(path): Params<DistrictPath>) -> laravel::Result<Response> {
    let Ok(id) = Uuid::parse_str(&path.district) else {
        return Ok(
            bad_request(format!("{:?} is not a District ID", path.district)).into_response(),
        );
    };
    let current = match District::find(id).await? {
        Some(district) => load_district(district).await?,
        None => None,
    };
    let Some(district) = current else {
        if let Some(removed_at) = record_removed_at(RecordType::District, id).await? {
            return Ok((
                StatusCode::GONE,
                Json(DistrictRemoved {
                    error: "This District was removed.",
                    removed_at,
                }),
            )
                .into_response());
        }
        return Ok(not_found("District not found").into_response());
    };
    Ok(Json(DistrictDetailResource {
        district,
        businesses: OwnedBusinesses::load(Owner {
            kind: OwnerKind::District,
            id,
        })
        .await?,
    })
    .into_response())
}

/// List a District's Revisions, newest first, without exposing their contents.
pub async fn revisions(
    Params(path): Params<DistrictPath>,
    query: Result<RawQuery<RevisionQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RevisionPage>> {
    let (after, limit) = match revision_paging(query) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(id) = Uuid::parse_str(&path.district) else {
        return Ok(Err(bad_request(format!(
            "{:?} is not a District ID",
            path.district
        ))));
    };
    if District::find(id).await?.is_none()
        && record_removed_at(RecordType::District, id).await?.is_none()
    {
        return Ok(Err(not_found("District not found")));
    }
    Ok(Ok(Json(
        list_revisions(
            RevisionScope::Record(RecordType::District, id),
            after,
            limit,
        )
        .await?,
    )))
}
