use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::handlers::operators::OperatorPath;
use crate::http::resources::operator::{OperatorPageResource, current_operator, list_operators};
use crate::http::resources::{RevisionPage, RevisionScope, list_revisions, record_removed_at};
use crate::models::{Operator, RecordType};

use super::{
    ApiResult, RevisionQuery, bad_request, default_limit, not_found, paging, revision_paging,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListOperatorsQuery {
    /// Cursor from the previous page's `next` field.
    pub after: Option<String>,
    /// Maximum number of Operators to return (1 to 100, default 50).
    #[schemars(
        with = "Option<u64>",
        range(min = 1, max = 100),
        default = "default_limit"
    )]
    pub limit: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct OperatorRemoved {
    error: &'static str,
    removed_at: String,
}

pub async fn index(
    query: Result<RawQuery<ListOperatorsQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<OperatorPageResource>> {
    let RawQuery(query) = match query {
        Ok(query) => query,
        Err(error) => return Ok(Err(bad_request(error.body_text()))),
    };
    let (after, limit) = match paging(query.after, query.limit) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    Ok(Ok(Json(list_operators(after, limit).await?)))
}

pub async fn show(Params(path): Params<OperatorPath>) -> laravel::Result<Response> {
    let Ok(id) = Uuid::parse_str(&path.operator) else {
        return Ok(
            bad_request(format!("{:?} is not an Operator ID", path.operator)).into_response(),
        );
    };
    if let Some((operator, _)) = current_operator(id).await? {
        return Ok(Json(operator).into_response());
    }
    if let Some(removed_at) = record_removed_at(RecordType::Operator, id).await? {
        return Ok((
            StatusCode::GONE,
            Json(OperatorRemoved {
                error: "This Operator was removed.",
                removed_at,
            }),
        )
            .into_response());
    }
    Ok(not_found("Operator not found").into_response())
}

pub async fn revisions(
    Params(path): Params<OperatorPath>,
    query: Result<RawQuery<RevisionQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RevisionPage>> {
    let (after, limit) = match revision_paging(query) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(id) = Uuid::parse_str(&path.operator) else {
        return Ok(Err(bad_request(format!(
            "{:?} is not an Operator ID",
            path.operator
        ))));
    };
    if Operator::find(id).await?.is_none()
        && record_removed_at(RecordType::Operator, id).await?.is_none()
    {
        return Ok(Err(not_found("Operator not found")));
    }
    Ok(Ok(Json(
        list_revisions(
            RevisionScope::Record(RecordType::Operator, id),
            after,
            limit,
        )
        .await?,
    )))
}
