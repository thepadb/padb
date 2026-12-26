use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::handlers::manufacturers::ManufacturerPath;
use crate::http::resources::manufacturer::{
    ManufacturerPageResource, current_manufacturer, list_manufacturers,
};
use crate::http::resources::{RevisionPage, RevisionScope, list_revisions, record_removed_at};
use crate::models::{Manufacturer, RecordType};

use super::{
    ApiResult, RevisionQuery, bad_request, default_limit, not_found, paging, revision_paging,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListManufacturersQuery {
    /// Cursor from the previous page's `next` field.
    pub after: Option<String>,
    /// Maximum number of Manufacturers to return (1 to 100, default 50).
    #[schemars(
        with = "Option<u64>",
        range(min = 1, max = 100),
        default = "default_limit"
    )]
    pub limit: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct ManufacturerRemoved {
    error: &'static str,
    removed_at: String,
}

pub async fn index(
    query: Result<RawQuery<ListManufacturersQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<ManufacturerPageResource>> {
    let RawQuery(query) = match query {
        Ok(query) => query,
        Err(error) => return Ok(Err(bad_request(error.body_text()))),
    };
    let (after, limit) = match paging(query.after, query.limit) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    Ok(Ok(Json(list_manufacturers(after, limit).await?)))
}

pub async fn show(Params(path): Params<ManufacturerPath>) -> laravel::Result<Response> {
    let Ok(id) = Uuid::parse_str(&path.manufacturer) else {
        return Ok(
            bad_request(format!("{:?} is not a Manufacturer ID", path.manufacturer))
                .into_response(),
        );
    };
    if let Some((manufacturer, _)) = current_manufacturer(id).await? {
        return Ok(Json(manufacturer).into_response());
    }
    if let Some(removed_at) = record_removed_at(RecordType::Manufacturer, id).await? {
        return Ok((
            StatusCode::GONE,
            Json(ManufacturerRemoved {
                error: "This Manufacturer was removed.",
                removed_at,
            }),
        )
            .into_response());
    }
    Ok(not_found("Manufacturer not found").into_response())
}

pub async fn revisions(
    Params(path): Params<ManufacturerPath>,
    query: Result<RawQuery<RevisionQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RevisionPage>> {
    let (after, limit) = match revision_paging(query) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(id) = Uuid::parse_str(&path.manufacturer) else {
        return Ok(Err(bad_request(format!(
            "{:?} is not a Manufacturer ID",
            path.manufacturer
        ))));
    };
    if Manufacturer::find(id).await?.is_none()
        && record_removed_at(RecordType::Manufacturer, id)
            .await?
            .is_none()
    {
        return Ok(Err(not_found("Manufacturer not found")));
    }
    Ok(Ok(Json(
        list_revisions(
            RevisionScope::Record(RecordType::Manufacturer, id),
            after,
            limit,
        )
        .await?,
    )))
}
