//! Moderators and Admins banning and unbanning accounts: only on the internal router, as nobody else may see a ban.
//! See ADR 0013 and ADR 0014

use axum::extract::{Path, State};
use axum::http::StatusCode;
use sqlx::{PgConnection, PgPool};

use crate::contributor::{ContributorId, Role, SavingContributor};
use crate::error::{ApiError, ErrorBody, Forbidden};
use crate::moderation::Target;

/// Whether `moderator`, a Moderator or Admin, may ban or unban `target`: never their own account, and a Moderator only
/// a Contributor's or Trusted Contributor's. See ADR 0013
pub fn check(
    target: &Target,
    SavingContributor(id, role): &SavingContributor,
) -> Result<(), ApiError> {
    if target.id == *id {
        return Err(ApiError::Forbidden(
            Forbidden::CannotTargetSelf,
            "You can't ban or unban yourself.".to_owned(),
        ));
    }
    if *role < Role::Admin && target.role >= Role::Moderator {
        return Err(ApiError::Forbidden(
            Forbidden::CannotTargetRole,
            "Only an Admin can ban or unban a Moderator or Admin.".to_owned(),
        ));
    }
    Ok(())
}

/// The account with `username`, in any case, that `moderator` may ban or unban, held until `tx` ends so its role can't
/// change meanwhile; or `404`, or `403` with why not. See ADR 0013
async fn target(
    tx: &mut PgConnection,
    moderator: &SavingContributor,
    username: &str,
) -> Result<Target, ApiError> {
    moderator.1.at_least(Role::Moderator)?;
    let target = Target::lock(tx, username).await?;
    check(&target, moderator)?;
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
