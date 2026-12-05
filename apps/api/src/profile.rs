//! Contributors' public profiles: who they are and what they've saved, for anyone to read. See ADR 0013 and ADR 0014

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::contributor::{ContributorId, Role};
use crate::error::{ApiError, ErrorBody};
use crate::revision::{self, RevisionList, RevisionPage, RevisionPaging};

/// A Contributor as anyone may see them. Never whether they're banned, which only Moderators and Admins may see.
#[derive(Debug, Serialize, ToSchema)]
pub struct ContributorProfile {
    /// As they chose it; `deleted-…` for a deleted account, `system` for saves no person made
    pub username: String,
    /// When they joined, in UTC, e.g. `2026-12-03T10:15:00Z`
    pub created_at: String,
    pub role: Role,
}

/// The Contributor with `username`, in any case, with their ID, or `404`. Any Contributor, including the system one
/// and deleted accounts under their anonymised usernames.
async fn find(
    db: &PgPool,
    username: &str,
) -> Result<(ContributorId, ContributorProfile), ApiError> {
    sqlx::query!(
        r#"SELECT id AS "id: ContributorId", username,
             to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!",
             role AS "role: Role"
         FROM contributor WHERE lower(username) = lower($1)"#,
        username,
    )
    .fetch_optional(db)
    .await?
    .map(|row| {
        (
            row.id,
            ContributorProfile {
                username: row.username,
                created_at: row.created_at,
                role: row.role,
            },
        )
    })
    .ok_or(ApiError::NotFound("Contributor"))
}

/// Get a Contributor's profile
///
/// Their username, when they joined and their role. A deleted account answers under its anonymised username. See
/// ADR 0013
#[utoipa::path(
    get,
    path = "/v1/contributors/{username}",
    params(("username" = String, Path, description = "Their username, in any case")),
    responses(
        (status = 200, description = "The Contributor's profile", body = ContributorProfile),
        (status = 404, description = "No Contributor has this username", body = ErrorBody),
    ),
)]
pub async fn get_contributor_profile(
    State(db): State<PgPool>,
    Path(username): Path<String>,
) -> Result<Json<ContributorProfile>, ApiError> {
    let (_, profile) = find(&db, &username).await?;
    Ok(Json(profile))
}

/// List a Contributor's Revisions
///
/// Every Revision they've saved of a record that has been public, of every record type, newest first, Pending ones
/// included, in the same shape as a record's history: so not a Pending creation's, whose record doesn't exist yet. A
/// Revision erased by an Admin Delete names neither its record nor anything it held, only who erased it, when, and
/// the Delete's public reason. Pages forwards by cursor, staying the same while new Revisions land. See ADR 0003,
/// ADR 0012 and ADR 0014
#[utoipa::path(
    get,
    path = "/v1/contributors/{username}/revisions",
    params(("username" = String, Path, description = "Their username, in any case"), RevisionPaging),
    responses(
        (status = 200, description = "A page of the Contributor's Revisions", body = RevisionPage),
        (status = 400, description = "The cursor or limit cannot be read", body = ErrorBody),
        (status = 404, description = "No Contributor has this username", body = ErrorBody),
    ),
)]
pub async fn list_contributor_revisions(
    State(db): State<PgPool>,
    Path(username): Path<String>,
    query: Result<Query<RevisionPaging>, QueryRejection>,
) -> Result<Json<RevisionPage>, ApiError> {
    let Query(query) = query.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let after = revision::cursor(query.after)?;
    let limit = revision::limit(query.limit)?;
    let (author, _) = find(&db, &username).await?;
    let page = revision::list(&db, RevisionList::OnProfile(author), after, limit).await?;
    Ok(Json(page))
}
