//! What only Moderators and Admins may see of an account: its ban, who last changed its role, whether it's in review,
//! and what they may do to it; and the account they're acting on, found by username. Only on the internal router.
//! See ADR 0013 and ADR 0014

use axum::Json;
use axum::extract::{Path, State};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;

use crate::bans;
use crate::contributor::{ContributorId, Role, SavingContributor};
use crate::error::{ApiError, ErrorBody};
use crate::roles;

/// An account's ban and last role change, as only Moderators and Admins may see them.
#[derive(Debug, Serialize, ToSchema)]
pub struct Moderation {
    /// When they were banned, in UTC, e.g. `2026-12-03T10:15:00Z`; null while they aren't
    #[schema(required)]
    pub banned_at: Option<String>,
    /// Who banned them, by username: `system` from the command line; null while they aren't banned
    #[schema(required)]
    pub banned_by: Option<String>,
    /// Whether you may ban or unban them
    pub can_ban: bool,
    /// When their role was last changed, in UTC, e.g. `2026-12-03T10:15:00Z`; null if it never has been since this was
    /// recorded
    #[schema(required)]
    pub role_changed_at: Option<String>,
    /// Who last changed their role, by username: `system` from the command line; null if nobody has since this was
    /// recorded
    #[schema(required)]
    pub role_changed_by: Option<String>,
    /// Whether you may change their role
    pub can_change_role: bool,
    /// Whether their saves are Pending: they haven't passed review, or were Demoted. See ADR 0013
    pub in_review: bool,
}

/// The account being moderated.
pub struct Target {
    pub id: ContributorId,
    pub role: Role,
}

impl Target {
    /// The account with `username`, in any case, held until `tx` ends so neither its role nor its ban can change
    /// meanwhile; or `404`. Never the system Contributor, nor a deleted one, which have no Better Auth user to act on.
    /// See ADR 0013
    pub async fn lock(tx: &mut PgConnection, username: &str) -> Result<Self, ApiError> {
        sqlx::query_as!(
            Self,
            r#"SELECT id AS "id: ContributorId", role AS "role: Role" FROM contributor
             WHERE lower(username) = lower($1) AND auth_user_id IS NOT NULL
             FOR UPDATE"#,
            username,
        )
        .fetch_optional(tx)
        .await?
        .ok_or(ApiError::NotFound("Contributor"))
    }
}

/// Get an account's moderation
///
/// Whether the account with `username`, in any case, is banned, since when and by whom; who last changed its role and
/// when; whether it's in review; and whether you may ban them or change their role. For Moderators and Admins: the
/// public profile never says. See ADR 0013 and ADR 0014
#[utoipa::path(
    get,
    path = "/contributors/{username}/moderation",
    params(("username" = String, Path, description = "Their username, in any case")),
    security(("bearer" = [])),
    responses(
        (status = 200, description = "Their ban, if any, last role change and whether they're in review", body = Moderation),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not see it: `code` is `no_contributor`, `terms_outdated`, `banned` or `not_allowed`", body = ErrorBody),
        (status = 404, description = "No Contributor has this username", body = ErrorBody),
    ),
)]
pub async fn get_moderation(
    State(db): State<PgPool>,
    moderator: SavingContributor,
    Path(username): Path<String>,
) -> Result<Json<Moderation>, ApiError> {
    moderator.1.at_least(Role::Moderator)?;
    let row = sqlx::query!(
        r#"SELECT c.id AS "id: ContributorId", c.role AS "role: Role",
             to_char(c.banned_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS banned_at,
             b.username AS "banned_by?",
             to_char(c.role_changed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS role_changed_at,
             r.username AS "role_changed_by?",
             c.review_passed_at IS NULL AS "in_review!"
         FROM contributor c
             LEFT JOIN contributor b ON b.id = c.banned_by
             LEFT JOIN contributor r ON r.id = c.role_changed_by
         WHERE lower(c.username) = lower($1) AND c.auth_user_id IS NOT NULL"#,
        username,
    )
    .fetch_optional(&db)
    .await?
    .ok_or(ApiError::NotFound("Contributor"))?;
    let target = Target {
        id: row.id,
        role: row.role,
    };
    Ok(Json(Moderation {
        banned_at: row.banned_at,
        banned_by: row.banned_by,
        can_ban: bans::check(&target, &moderator).is_ok(),
        role_changed_at: row.role_changed_at,
        role_changed_by: row.role_changed_by,
        can_change_role: roles::check(&target, &moderator).is_ok(),
        in_review: row.in_review,
    }))
}
