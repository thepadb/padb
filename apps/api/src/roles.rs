//! Admins changing other accounts' roles: only on the internal router. See ADR 0013 and ADR 0014

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::contributor::{ContributorId, Role, SavingContributor};
use crate::error::{ApiError, ErrorBody, Forbidden};
use crate::moderation::Target;

/// What changing a role sends.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RoleChange {
    /// The role they're to have
    pub role: Role,
}

/// Whether `admin` may change `target`'s role: only an Admin, and never their own. See ADR 0013
pub fn check(
    target: &Target,
    SavingContributor(id, role): &SavingContributor,
) -> Result<(), ApiError> {
    role.at_least(Role::Admin)?;
    if target.id == *id {
        return Err(ApiError::Forbidden(
            Forbidden::CannotTargetSelf,
            "You can't change your own role.".to_owned(),
        ));
    }
    Ok(())
}

/// Change an account's role
///
/// Gives the account with `username`, in any case, `role`, up or down, from their next request on, with no new sign-in
/// needed, since every request looks their role up. Records who changed it and when; giving them the role they have
/// changes nothing, not even those. For Admins, on anyone but themselves. See ADR 0013
#[utoipa::path(
    post,
    path = "/contributors/{username}/role",
    params(("username" = String, Path, description = "Their username, in any case")),
    request_body = RoleChange,
    security(("bearer" = [])),
    responses(
        (status = 204, description = "They have the role"),
        (status = 400, description = "The body is not JSON, or `role` is not a role", body = ErrorBody),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not change their role: `code` is `no_contributor`, `terms_outdated`, `banned`, `not_allowed` or `cannot_target_self`", body = ErrorBody),
        (status = 404, description = "No Contributor has this username", body = ErrorBody),
    ),
)]
pub async fn change_role(
    State(db): State<PgPool>,
    admin: SavingContributor,
    Path(username): Path<String>,
    change: Result<Json<RoleChange>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    admin.1.at_least(Role::Admin)?;
    let Json(RoleChange { role }) = change.map_err(|rejection| {
        // An unknown role is a malformed request, not a refused one, so `400` rather than axum's `422`
        let data = matches!(rejection, JsonRejection::JsonDataError(_));
        match ApiError::from(rejection) {
            ApiError::UnreadableBody(_, message) if data => ApiError::BadRequest(message),
            error => error,
        }
    })?;
    let mut tx = db.begin().await?;
    let target = Target::lock(&mut tx, &username).await?;
    check(&target, &admin)?;
    // Giving them the role they have changes nothing, not even who last changed it. See ADR 0013
    sqlx::query!(
        "UPDATE contributor SET role = $2, role_changed_at = now(), role_changed_by = $3
         WHERE id = $1 AND role <> $2",
        target.id as ContributorId,
        role as Role,
        admin.0 as ContributorId,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
