//! The public Change Feed. See ADR 0011.

use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{Json, Request};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{ApiResult, bad_request, default_limit, paging, strict_params};
use crate::http::resources::change::{ChangeCursor, ChangePageResource, list_changes};

/// Query parameters for `GET /api/v1/changes`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListChangesQuery {
    /// Cursor from the previous page's `next` field. Omit to read from the first change.
    pub after: Option<String>,
    /// Maximum number of entries to return (1 to 100, default 50).
    #[schemars(with = "Option<u64>", default = "default_limit")]
    #[schemars(range(min = 1, max = 100))]
    pub limit: Option<String>,
}

/// List changes to public records, oldest first, with each record's current state.
pub async fn index(
    query: Result<RawQuery<ListChangesQuery>, QueryRejection>,
    request: Request,
) -> laravel::Result<ApiResult<ChangePageResource>> {
    if let Err(error) = strict_params(&request, &["after", "limit"]) {
        return Ok(Err(error));
    }
    let RawQuery(query) = match query {
        Ok(query) => query,
        Err(error) => return Ok(Err(bad_request(error.body_text()))),
    };
    let limit = match paging(None, query.limit) {
        Ok((_, limit)) => limit,
        Err(error) => return Ok(Err(error)),
    };
    let after = match query.after {
        Some(raw) => match ChangeCursor::parse(&raw) {
            Some(cursor) => Some(cursor),
            None => return Ok(Err(bad_request(format!("{raw:?} is not a cursor")))),
        },
        None => None,
    };
    Ok(Ok(Json(list_changes(after, limit).await?)))
}
