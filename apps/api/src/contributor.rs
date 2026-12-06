//! Contributors, who author every Revision, created at onboarding. See ADR 0013

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRef, FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::TermsVersion;
use crate::auth::{Caller, TokenCheck};
use crate::error::{ApiError, ErrorBody, Forbidden};

/// A Contributor's ID. See ADR 0008
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct ContributorId(Uuid);

impl ContributorId {
    /// Seeded by the first migration; authors saves until Contributors sign in. See ADR 0013
    pub const SYSTEM: Self = Self(Uuid::from_u128(0x00000000_0000_7000_8000_000000000001));
}

/// The Contributor saving, from a valid bearer token: onboarded, on the current terms and not banned. Any route taking it
/// answers `401` without a valid token, and `403` with a reason code when its Contributor may not save. Carries their
/// role, for routes that need more than a Contributor. See ADR 0013 and ADR 0014
pub struct SavingContributor(pub ContributorId, pub Role);

impl<S> FromRequestParts<S> for SavingContributor
where
    PgPool: FromRef<S>,
    TokenCheck: FromRef<S>,
    TermsVersion: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let caller = Caller::from_request_parts(parts, state).await?;
        let TermsVersion(current) = TermsVersion::from_ref(state);
        let contributor = Onboarded::find(&PgPool::from_ref(state), &caller)
            .await?
            .ok_or_else(|| {
                ApiError::Forbidden(
                    Forbidden::NoContributor,
                    "Choose a username before you edit.".to_owned(),
                )
            })?;
        if contributor.banned {
            return Err(ApiError::Forbidden(
                Forbidden::Banned,
                "Your account is banned from editing.".to_owned(),
            ));
        }
        if contributor.terms_version != *current {
            return Err(ApiError::Forbidden(
                Forbidden::TermsOutdated,
                "The contributor terms have changed. Accept the current ones before you edit."
                    .to_owned(),
            ));
        }
        // Whether a save is Pending is decided as it's written, by their review state then. See ADR 0013
        Ok(Self(contributor.id, contributor.role))
    }
}

/// The caller's Contributor, once they've onboarded.
pub struct Onboarded {
    pub id: ContributorId,
    pub username: String,
    /// The version of the contributor terms they last accepted
    pub terms_version: String,
    pub banned: bool,
    pub role: Role,
}

impl Onboarded {
    /// `caller`'s Contributor, or none if they haven't onboarded. See ADR 0013
    pub async fn find(db: &PgPool, caller: &Caller) -> Result<Option<Self>, sqlx::Error> {
        // A row with no terms accepted was made before onboarding existed, so it hasn't onboarded
        sqlx::query_as!(
            Self,
            r#"SELECT id AS "id: ContributorId", username, terms_version AS "terms_version!",
                 banned_at IS NOT NULL AS "banned!", role AS "role: Role"
             FROM contributor WHERE auth_user_id = $1 AND terms_version IS NOT NULL"#,
            caller.user_id,
        )
        .fetch_optional(db)
        .await
    }
}

/// Names no one may choose, since they would pass for PADB itself or a deleted account.
pub const RESERVED_USERNAMES: [&str; 4] = ["system", "admin", "moderator", "padb"];
pub const DELETED_USERNAME_PREFIX: &str = "deleted-";

/// A Contributor's public username: 3 to 30 of `A-Z a-z 0-9 _ -`, and not reserved in any case.
/// Kept in the case typed; unique ignoring case (`contributor_username_lower_key`).
///
/// Checked in the handler rather than as the body is read, so a broken one is answered as the `username` field's error.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Username(String);

impl TryFrom<String> for Username {
    type Error = &'static str;

    fn try_from(username: String) -> Result<Self, Self::Error> {
        if !(3..=30).contains(&username.chars().count()) {
            return Err("Use 3 to 30 characters.");
        }
        if !username
            .bytes()
            .all(|byte| matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
        {
            return Err("Use only letters, numbers, _ and -.");
        }
        let lower = username.to_ascii_lowercase();
        if RESERVED_USERNAMES.contains(&lower.as_str())
            || lower.starts_with(DELETED_USERNAME_PREFIX)
        {
            return Err("That username is reserved. Choose another.");
        }
        Ok(Self(username))
    }
}

impl Username {
    /// `username`, or why not, as the `username` field's error.
    fn checked(username: String) -> Result<Self, ApiError> {
        Self::try_from(username)
            .map_err(|message| ApiError::InvalidField("username", message.to_owned()))
    }
}

/// `error` as a taken username when another Contributor has it in any case; otherwise as it is.
fn map_username_conflict(error: sqlx::Error) -> ApiError {
    match &error {
        sqlx::Error::Database(database)
            if database.constraint() == Some("contributor_username_lower_key") =>
        {
            ApiError::Conflict(
                Some("username"),
                "That username is taken. Choose another.".to_owned(),
            )
        }
        _ => ApiError::Database(error),
    }
}

/// A signed-in person's public face on PADB.
#[derive(Debug, Serialize, ToSchema)]
pub struct Contributor {
    /// UUIDv7. See ADR 0008
    #[schema(value_type = Uuid)]
    pub id: ContributorId,
    pub username: String,
    /// The version of the contributor terms they last accepted, e.g. `2026-12-01`
    pub terms_version: String,
    pub role: Role,
}

/// What a Contributor may do beyond editing, from least to most trusted. See ADR 0013
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema, sqlx::Type,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "role", rename_all = "snake_case")]
pub enum Role {
    Contributor,
    /// Rejects anyone's Revisions, and will Lock fields
    TrustedContributor,
    /// Accepts Pending Revisions, and promotes and Demotes Contributors
    Moderator,
    /// Changes others' roles, and Deletes records
    Admin,
}

impl Role {
    /// Refuses with `403` `not_allowed` unless this role is `least` or above.
    pub fn at_least(self, least: Self) -> Result<(), ApiError> {
        if self < least {
            return Err(ApiError::Forbidden(
                Forbidden::NotAllowed,
                "Your role doesn't allow this.".to_owned(),
            ));
        }
        Ok(())
    }
}

/// What onboarding sends: a username, and the contributor terms accepted.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewContributor {
    /// 3 to 30 of `a-z 0-9 _ -`, not taken in any case and not reserved
    #[schema(example = "coaster_fan")]
    pub username: String,
    /// The version of the contributor terms accepted; only the current one is
    #[schema(example = "2026-12-01")]
    pub terms_version: String,
}

/// Create your Contributor
///
/// Onboarding, once per signed-in person: choose a username and accept the current contributor terms. See ADR 0013
#[utoipa::path(
    post,
    path = "/contributors",
    request_body = NewContributor,
    security(("bearer" = [])),
    responses(
        (status = 201, description = "Your Contributor, as saved", body = Contributor),
        (status = 400, description = "The body is not JSON", body = ErrorBody),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 409, description = "You already have a Contributor, or the username is taken (`field` is `username`)", body = ErrorBody),
        (status = 422, description = "The username breaks a rule, or the terms version is not current; `field` names which", body = ErrorBody),
    ),
)]
pub async fn create_contributor(
    State(db): State<PgPool>,
    State(TermsVersion(current)): State<TermsVersion>,
    caller: Caller,
    new: Result<Json<NewContributor>, JsonRejection>,
) -> Result<(StatusCode, Json<Contributor>), ApiError> {
    let Json(NewContributor {
        username,
        terms_version,
    }) = new?;
    if terms_version != *current {
        return Err(ApiError::InvalidField(
            "terms_version",
            "These terms have changed. Reload the page to read the current ones.".to_owned(),
        ));
    }
    let Username(username) = Username::checked(username)?;

    // A row of theirs with no terms accepted, made before onboarding existed, is completed rather than left in the way;
    // one with terms accepted returns nothing, so they've onboarded already
    let created = sqlx::query_as!(
        Contributor,
        r#"INSERT INTO contributor (auth_user_id, username, terms_accepted_at, terms_version)
         VALUES ($1, $2, now(), $3)
         ON CONFLICT (auth_user_id) DO UPDATE
             SET username = excluded.username,
                 terms_accepted_at = excluded.terms_accepted_at,
                 terms_version = excluded.terms_version
             WHERE contributor.terms_version IS NULL
         RETURNING id AS "id: ContributorId", username, terms_version AS "terms_version!", role AS "role: Role""#,
        caller.user_id,
        username,
        terms_version,
    )
    .fetch_optional(&db)
    .await
    .map_err(map_username_conflict)?
    .ok_or_else(|| ApiError::Conflict(None, "You've already chosen a username.".to_owned()))?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// Get your Contributor
///
/// `404` until you have onboarded. See ADR 0013
#[utoipa::path(
    get,
    path = "/contributors/me",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "Your Contributor", body = Contributor),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 404, description = "You have not onboarded yet", body = ErrorBody),
    ),
)]
pub async fn get_my_contributor(
    State(db): State<PgPool>,
    caller: Caller,
) -> Result<Json<Contributor>, ApiError> {
    let Onboarded {
        id,
        username,
        terms_version,
        role,
        ..
    } = Onboarded::find(&db, &caller)
        .await?
        .ok_or(ApiError::NotFound("Contributor"))?;
    Ok(Json(Contributor {
        id,
        username,
        terms_version,
        role,
    }))
}

/// What a username change sends.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ContributorUpdate {
    /// 3 to 30 of `a-z 0-9 _ -`, not taken in any case and not reserved
    #[schema(example = "coaster_fan")]
    pub username: String,
}

/// Change your username
///
/// The same rules as onboarding, and only by a Contributor who may save: onboarded, on the current terms and not banned,
/// since their username shows beside every edit of theirs. Writes no Revision and no Change Feed entry: Revisions link
/// to their Contributor by ID, so every one of yours shows the new username. See ADR 0013
#[utoipa::path(
    patch,
    path = "/contributors/me",
    request_body = ContributorUpdate,
    security(("bearer" = [])),
    responses(
        (status = 200, description = "Your Contributor, as saved", body = Contributor),
        (status = 400, description = "The body is not JSON", body = ErrorBody),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not change it: `code` is `no_contributor`, `terms_outdated` or `banned`", body = ErrorBody),
        (status = 409, description = "The username is taken (`field` is `username`)", body = ErrorBody),
        (status = 422, description = "The username breaks a rule (`field` is `username`)", body = ErrorBody),
    ),
)]
pub async fn update_my_contributor(
    State(db): State<PgPool>,
    SavingContributor(id, _): SavingContributor,
    update: Result<Json<ContributorUpdate>, JsonRejection>,
) -> Result<Json<Contributor>, ApiError> {
    let Json(ContributorUpdate { username }) = update?;
    let Username(username) = Username::checked(username)?;
    let renamed = sqlx::query_as!(
        Contributor,
        r#"UPDATE contributor SET username = $2
         WHERE id = $1
         RETURNING id AS "id: ContributorId", username, terms_version AS "terms_version!", role AS "role: Role""#,
        id as ContributorId,
        username,
    )
    .fetch_one(&db)
    .await
    .map_err(map_username_conflict)?;
    Ok(Json(renamed))
}

/// Delete your account
///
/// Anonymises your Contributor: its username becomes `deleted-` and the last 12 hex digits of its ID, the random part
/// of a UUIDv7 (ADR 0008), and it's no longer linked to your Better Auth user, so your token can no longer save. Your
/// Revisions stay, shown under that username. Writes no Revision and no Change Feed entry.
///
/// Anyone signed in may, whatever their terms or ban. Answers `204` with no Contributor to anonymise too, so the
/// website can retry deleting the Better Auth user after this. See ADR 0013
#[utoipa::path(
    delete,
    path = "/contributors/me",
    security(("bearer" = [])),
    responses(
        (status = 204, description = "Your Contributor, if you had one, is anonymised"),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
    ),
)]
pub async fn delete_my_contributor(
    State(db): State<PgPool>,
    caller: Caller,
) -> Result<StatusCode, ApiError> {
    sqlx::query!(
        "UPDATE contributor
         SET username = $2 || right(replace(id::text, '-', ''), 12), auth_user_id = NULL
         WHERE auth_user_id = $1",
        caller.user_id,
        DELETED_USERNAME_PREFIX,
    )
    .execute(&db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What accepting changed contributor terms sends.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TermsAcceptance {
    /// The version of the contributor terms accepted; only the current one is
    #[schema(example = "2026-12-01")]
    pub terms_version: String,
}

/// Accept the current contributor terms
///
/// For an onboarded Contributor answered `403` `terms_outdated` once the terms changed: records the current version
/// accepted, so their saves succeed again. Refused while they're banned. See ADR 0013
#[utoipa::path(
    post,
    path = "/contributors/me/terms",
    request_body = TermsAcceptance,
    security(("bearer" = [])),
    responses(
        (status = 200, description = "Your Contributor, on the current terms", body = Contributor),
        (status = 400, description = "The body is not JSON", body = ErrorBody),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not accept them: `code` is `no_contributor` or `banned`", body = ErrorBody),
        (status = 422, description = "The terms version is not current (`field` is `terms_version`)", body = ErrorBody),
    ),
)]
pub async fn accept_terms(
    State(db): State<PgPool>,
    State(TermsVersion(current)): State<TermsVersion>,
    caller: Caller,
    acceptance: Result<Json<TermsAcceptance>, JsonRejection>,
) -> Result<Json<Contributor>, ApiError> {
    let Json(TermsAcceptance { terms_version }) = acceptance?;
    if terms_version != *current {
        return Err(ApiError::InvalidField(
            "terms_version",
            "These terms have changed. Reload the page to read the current ones.".to_owned(),
        ));
    }
    let contributor = Onboarded::find(&db, &caller).await?.ok_or_else(|| {
        ApiError::Forbidden(
            Forbidden::NoContributor,
            "Choose a username before you accept the terms.".to_owned(),
        )
    })?;
    if contributor.banned {
        return Err(ApiError::Forbidden(
            Forbidden::Banned,
            "Your account is banned from editing.".to_owned(),
        ));
    }
    // Accepting again what they're already on keeps when they first did; a ban made since refuses it
    sqlx::query_as!(
        Contributor,
        r#"UPDATE contributor
         SET terms_accepted_at = CASE WHEN terms_version = $2 THEN terms_accepted_at ELSE now() END,
             terms_version = $2
         WHERE auth_user_id = $1 AND banned_at IS NULL
         RETURNING id AS "id: ContributorId", username, terms_version AS "terms_version!", role AS "role: Role""#,
        caller.user_id,
        terms_version,
    )
    .fetch_optional(&db)
    .await?
    .map(Json)
    .ok_or_else(|| {
        ApiError::Forbidden(
            Forbidden::Banned,
            "Your account is banned from editing.".to_owned(),
        )
    })
}

/// Promote a Contributor
///
/// Passes the Contributor with `username`, in any case, through review, so their saves go live from the next one on;
/// their Revisions still Pending stay Pending. Promoting again keeps when they first passed. For Moderators and Admins.
/// See ADR 0013
#[utoipa::path(
    post,
    path = "/contributors/{username}/promote",
    params(("username" = String, Path, description = "Their username, in any case")),
    security(("bearer" = [])),
    responses(
        (status = 204, description = "They've passed review"),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not promote them: `code` is `no_contributor`, `terms_outdated`, `banned` or `not_allowed`", body = ErrorBody),
        (status = 404, description = "No Contributor has this username", body = ErrorBody),
    ),
)]
pub async fn promote_contributor(
    State(db): State<PgPool>,
    SavingContributor(_, role): SavingContributor,
    Path(username): Path<String>,
) -> Result<StatusCode, ApiError> {
    role.at_least(Role::Moderator)?;
    // Recorded, not calculated. See ADR 0013
    // Never the system Contributor, nor a deleted one, which have no Better Auth user
    let updated = sqlx::query!(
        "UPDATE contributor SET review_passed_at = coalesce(review_passed_at, now())
         WHERE lower(username) = lower($1) AND auth_user_id IS NOT NULL",
        username,
    )
    .execute(&db)
    .await?;
    no_content_if_any(updated.rows_affected())
}

/// Demote a Contributor
///
/// Puts the Contributor with `username`, in any case, back in review, so their saves are Pending from the next one on,
/// until an Accept reaches the threshold again or a Moderator promotes them. For Moderators and Admins. See ADR 0013
#[utoipa::path(
    post,
    path = "/contributors/{username}/demote",
    params(("username" = String, Path, description = "Their username, in any case")),
    security(("bearer" = [])),
    responses(
        (status = 204, description = "They're in review"),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not Demote them: `code` is `no_contributor`, `terms_outdated`, `banned` or `not_allowed`", body = ErrorBody),
        (status = 404, description = "No Contributor has this username", body = ErrorBody),
    ),
)]
pub async fn demote_contributor(
    State(db): State<PgPool>,
    SavingContributor(_, role): SavingContributor,
    Path(username): Path<String>,
) -> Result<StatusCode, ApiError> {
    role.at_least(Role::Moderator)?;
    // As for promoting
    let updated = sqlx::query!(
        "UPDATE contributor SET review_passed_at = NULL
         WHERE lower(username) = lower($1) AND auth_user_id IS NOT NULL",
        username,
    )
    .execute(&db)
    .await?;
    no_content_if_any(updated.rows_affected())
}

/// `204` when a Contributor's row was `updated`, or `404` when none was.
fn no_content_if_any(updated: u64) -> Result<StatusCode, ApiError> {
    match updated {
        0 => Err(ApiError::NotFound("Contributor")),
        _ => Ok(StatusCode::NO_CONTENT),
    }
}

#[cfg(test)]
mod tests {
    use super::{DELETED_USERNAME_PREFIX, RESERVED_USERNAMES, Username};

    #[test]
    fn usernames_follow_the_rules() {
        for ok in [
            "abc",
            "JustCarty",
            "coaster_fan-99",
            "deleted",
            &"z".repeat(30),
        ] {
            assert!(Username::try_from(ok.to_owned()).is_ok(), "{ok}");
        }
        for bad in [
            "ab",
            "a b",
            "äbc",
            "padb",
            "PADB",
            "deleted-x",
            "Deleted-x",
            &"z".repeat(31),
        ] {
            assert!(Username::try_from(bad.to_owned()).is_err(), "{bad}");
        }
    }

    /// The website's form checks usernames before sending them (`apps/website/src/lib/username.ts`); it must refuse what the API refuses.
    #[test]
    fn the_websites_check_reserves_the_same_names() {
        let website = include_str!("../../website/src/lib/username.ts");
        for name in RESERVED_USERNAMES.iter().chain([&DELETED_USERNAME_PREFIX]) {
            assert!(
                website.contains(&format!("'{name}'")),
                "the website's check doesn't reserve {name:?}"
            );
        }
    }
}
