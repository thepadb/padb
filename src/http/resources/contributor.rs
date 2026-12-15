use laravel::db;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::Serialize;

use crate::models::moderation::find_account;
use crate::models::{Role, User};

#[derive(Serialize, JsonSchema)]
pub struct ContributorProfile {
    pub username: String,
    pub created_at: String,
    pub role: Role,
}

#[derive(db::FromRow)]
struct PublicContributor {
    public_id: Uuid,
    username: String,
    created_at: String,
    role: Role,
}

pub async fn find_contributor(
    username: &str,
) -> laravel::Result<Option<(Uuid, ContributorProfile)>> {
    // See ADR 0021.
    let row: Option<PublicContributor> = db::query!(
        "SELECT public_id, username, role,
                to_char(coalesce(joined_at, terms_accepted_at, created_at), 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM users
         WHERE lower(username) = lower({username})
           AND (terms_accepted_at IS NOT NULL OR username = 'system')"
    )
    .select_one_as()
    .await?;
    Ok(row.map(|row| {
        (
            row.public_id,
            ContributorProfile {
                username: row.username,
                created_at: row.created_at,
                role: row.role,
            },
        )
    }))
}

/// What only a Moderator or Admin sees of an account on its profile, and what they may do to it. See ADR 0013
#[derive(Serialize, JsonSchema)]
pub struct ModerationResource {
    pub banned_at: Option<String>,
    pub banned_by: Option<String>,
    pub can_ban: bool,
    pub role_changed_at: Option<String>,
    pub role_changed_by: Option<String>,
    pub role_options: Vec<Role>,
    pub in_review: bool,
    pub can_change_standing: bool,
}

#[derive(db::FromRow)]
struct ModerationRow {
    banned_at: Option<String>,
    banned_by: Option<String>,
    role_changed_at: Option<String>,
    role_changed_by: Option<String>,
}

/// `username`'s moderation as `viewer` sees it, or None unless they may moderate and the account is onboarded.
pub async fn load_moderation(
    viewer: &User,
    username: &str,
) -> laravel::Result<Option<ModerationResource>> {
    if !viewer.may_moderate() {
        return Ok(None);
    }
    let Some(target) = find_account(username).await? else {
        return Ok(None);
    };
    let id = target.id;
    let row: ModerationRow = db::query!(
        "SELECT to_char(u.banned_at, 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS banned_at,
                banner.username AS banned_by,
                to_char(u.role_changed_at, 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS role_changed_at,
                changer.username AS role_changed_by
         FROM users u
         LEFT JOIN users banner ON banner.id = u.banned_by
         LEFT JOIN users changer ON changer.id = u.role_changed_by
         WHERE u.id = {id}"
    )
    .select_one_as()
    .await?
    .ok_or_else(|| laravel::Error::msg("The account went missing"))?;
    Ok(Some(ModerationResource {
        banned_at: row.banned_at,
        banned_by: row.banned_by,
        can_ban: viewer.may_ban(&target),
        role_changed_at: row.role_changed_at,
        role_changed_by: row.role_changed_by,
        role_options: Role::ALL
            .into_iter()
            .filter(|&role| viewer.may_change_role(&target, role))
            .collect(),
        in_review: target.review_passed_at.is_none(),
        can_change_standing: viewer.may_change_standing(&target),
    }))
}
