//! A Contributor's own Revisions, so they can follow what review made of them. See ADR 0012 and ADR 0013

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use serde::Deserialize;
use sqlx::PgPool;
use utoipa::IntoParams;
use uuid::Uuid;

use crate::auth::Caller;
use crate::contributor::Onboarded;
use crate::error::{ApiError, ErrorBody, Forbidden};
use crate::revision::{self, RevisionId, RevisionList, RevisionPage, RevisionState};

/// What a list of your Revisions is narrowed and paged by. Read as text so a bad value gets a JSON error.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListMyRevisions {
    /// The `next` cursor from the previous page; leave out for the first page
    after: Option<String>,
    /// How many Revisions to return
    // utoipa takes only literals here; they match revision::MAX_LIMIT and revision::DEFAULT_LIMIT
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, default = 50)]
    limit: Option<String>,
    /// Only Revisions of this record
    #[param(value_type = Option<Uuid>)]
    record_id: Option<String>,
    /// Only Revisions in this state
    #[param(value_type = Option<RevisionState>)]
    state: Option<String>,
}

/// `ListMyRevisions` once read.
struct Narrowing {
    after: Option<RevisionId>,
    limit: i64,
    record_id: Option<Uuid>,
    state: Option<RevisionState>,
}

impl ListMyRevisions {
    /// Refuses cursors, limits, record IDs and states that cannot be read.
    fn validate(self) -> Result<Narrowing, ApiError> {
        let after = revision::cursor(self.after)?;
        let limit = revision::limit(self.limit)?;
        let record_id = self
            .record_id
            .map(|id| {
                Uuid::parse_str(&id)
                    .map_err(|_| ApiError::BadRequest(format!("{id:?} is not a record ID")))
            })
            .transpose()?;
        let state = self
            .state
            .map(|state| state.parse().map_err(ApiError::BadRequest))
            .transpose()?;
        Ok(Narrowing {
            after,
            limit,
            record_id,
            state,
        })
    }
}

/// List your Revisions
///
/// Every Revision you've saved, newest first, with its state, any reason it was Rejected and any fields Superseded.
/// Anyone onboarded may, whatever their terms or ban. See ADR 0012 and ADR 0013
#[utoipa::path(
    get,
    path = "/contributors/me/revisions",
    params(ListMyRevisions),
    security(("bearer" = [])),
    responses(
        (status = 200, description = "A page of your Revisions", body = RevisionPage),
        (status = 400, description = "The cursor, limit, record ID or state cannot be read", body = ErrorBody),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You haven't onboarded: `code` is `no_contributor`", body = ErrorBody),
    ),
)]
pub async fn list_my_revisions(
    State(db): State<PgPool>,
    caller: Caller,
    query: Result<Query<ListMyRevisions>, QueryRejection>,
) -> Result<Json<RevisionPage>, ApiError> {
    let Query(query) = query.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let Narrowing {
        after,
        limit,
        record_id,
        state,
    } = query.validate()?;
    let contributor = Onboarded::find(&db, &caller)
        .await?
        .ok_or_else(|| {
            ApiError::Forbidden(
                Forbidden::NoContributor,
                "Choose a username before you edit.".to_owned(),
            )
        })?
        .id;
    let page = revision::list(
        &db,
        RevisionList::ByAuthor {
            author: contributor,
            record_id,
            state,
        },
        after,
        limit,
    )
    .await?;
    Ok(Json(page))
}
