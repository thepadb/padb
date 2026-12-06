//! Moderators and Admins banning and unbanning accounts, and reading who banned one and when: only on the internal
//! router, as nobody else may see a ban. See ADR 0013 and ADR 0014

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;

use crate::contributor::{ContributorId, Role, SavingContributor};
use crate::error::{ApiError, ErrorBody, Forbidden};

/// An account's ban, as only Moderators and Admins may see it.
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
}

/// The account being moderated.
struct Target {
    id: ContributorId,
    role: Role,
}

impl Target {
    /// Whether `moderator`, a Moderator or Admin, may ban or unban this account: never their own, and a Moderator only a
    /// Contributor's or Trusted Contributor's. See ADR 0013
    fn check(&self, SavingContributor(id, role): &SavingContributor) -> Result<(), ApiError> {
        if self.id == *id {
            return Err(ApiError::Forbidden(
                Forbidden::CannotTargetSelf,
                "You can't ban or unban yourself.".to_owned(),
            ));
        }
        if *role < Role::Admin && self.role >= Role::Moderator {
            return Err(ApiError::Forbidden(
                Forbidden::CannotTargetRole,
                "Only an Admin can ban or unban a Moderator or Admin.".to_owned(),
            ));
        }
        Ok(())
    }
}

/// The account with `username`, in any case, that `moderator` may ban or unban, held until `tx` ends so its role can't
/// change meanwhile; or `404`, or `403` with why not. Never the system Contributor, nor a deleted one, which have no
/// Better Auth user to ban. See ADR 0013
async fn target(
    tx: &mut PgConnection,
    moderator: &SavingContributor,
    username: &str,
) -> Result<Target, ApiError> {
    moderator.1.at_least(Role::Moderator)?;
    let target = sqlx::query_as!(
        Target,
        r#"SELECT id AS "id: ContributorId", role AS "role: Role" FROM contributor
         WHERE lower(username) = lower($1) AND auth_user_id IS NOT NULL
         FOR UPDATE"#,
        username,
    )
    .fetch_optional(tx)
    .await?
    .ok_or(ApiError::NotFound("Contributor"))?;
    target.check(moderator)?;
    Ok(target)
}

/// Ban an account
///
/// Refuses every save of the account with `username`, in any case, from the next one on, with no new sign-in needed,
/// since every write checks. Records who banned them and when; banning again keeps both. For Moderators, on a
/// Contributor or Trusted Contributor, and for Admins, on anyone; never on yourself. See ADR 0013
#[utoipa::path(
    post,
    path = "/contributors/{username}/ban",
    params(("username" = String, Path, description = "Their username, in any case")),
    security(("bearer" = [])),
    responses(
        (status = 204, description = "They're banned"),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not ban them: `code` is `no_contributor`, `terms_outdated`, `banned`, `not_allowed`, `cannot_target_self` or `cannot_target_role`", body = ErrorBody),
        (status = 404, description = "No Contributor has this username", body = ErrorBody),
    ),
)]
pub async fn ban_contributor(
    State(db): State<PgPool>,
    moderator: SavingContributor,
    Path(username): Path<String>,
) -> Result<StatusCode, ApiError> {
    let mut tx = db.begin().await?;
    let target = target(&mut tx, &moderator, &username).await?;
    sqlx::query!(
        "UPDATE contributor
         SET banned_at = coalesce(banned_at, now()), banned_by = coalesce(banned_by, $2)
         WHERE id = $1",
        target.id as ContributorId,
        moderator.0 as ContributorId,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Unban an account
///
/// Lets the account with `username`, in any case, save again, clearing who banned them and when; unbanning one that
/// isn't banned changes nothing. Allowed as for banning. See ADR 0013
#[utoipa::path(
    post,
    path = "/contributors/{username}/unban",
    params(("username" = String, Path, description = "Their username, in any case")),
    security(("bearer" = [])),
    responses(
        (status = 204, description = "They're not banned"),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not unban them: `code` is `no_contributor`, `terms_outdated`, `banned`, `not_allowed`, `cannot_target_self` or `cannot_target_role`", body = ErrorBody),
        (status = 404, description = "No Contributor has this username", body = ErrorBody),
    ),
)]
pub async fn unban_contributor(
    State(db): State<PgPool>,
    moderator: SavingContributor,
    Path(username): Path<String>,
) -> Result<StatusCode, ApiError> {
    let mut tx = db.begin().await?;
    let target = target(&mut tx, &moderator, &username).await?;
    sqlx::query!(
        "UPDATE contributor SET banned_at = NULL, banned_by = NULL WHERE id = $1",
        target.id as ContributorId,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Get an account's ban
///
/// Whether the account with `username`, in any case, is banned, since when and by whom, and whether you may ban or
/// unban them. For Moderators and Admins: the public profile never says. See ADR 0013 and ADR 0014
#[utoipa::path(
    get,
    path = "/contributors/{username}/moderation",
    params(("username" = String, Path, description = "Their username, in any case")),
    security(("bearer" = [])),
    responses(
        (status = 200, description = "Their ban, if any", body = Moderation),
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
             b.username AS "banned_by?"
         FROM contributor c LEFT JOIN contributor b ON b.id = c.banned_by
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
        can_ban: target.check(&moderator).is_ok(),
    }))
}
