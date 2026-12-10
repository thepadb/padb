use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::Json;
use laravel::routing::Params;

use super::{ApiResult, RevisionParams, not_found, revision_paging};
use crate::http::handlers::contributors::ContributorPath;
use crate::http::resources::{
    ContributorProfile, RevisionPage, RevisionScope, find_contributor, list_revisions,
};

pub async fn show(
    Params(path): Params<ContributorPath>,
) -> laravel::Result<ApiResult<ContributorProfile>> {
    let Some((_, profile)) = find_contributor(&path.username).await? else {
        return Ok(Err(not_found("Contributor not found")));
    };
    Ok(Ok(Json(profile)))
}

pub async fn revisions(
    Params(path): Params<ContributorPath>,
    query: Result<RawQuery<RevisionParams>, QueryRejection>,
) -> laravel::Result<ApiResult<RevisionPage>> {
    let (after, limit) = match revision_paging(query) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let Some((id, _)) = find_contributor(&path.username).await? else {
        return Ok(Err(not_found("Contributor not found")));
    };
    Ok(Ok(Json(
        list_revisions(RevisionScope::Contributor(id), after, limit).await?,
    )))
}
