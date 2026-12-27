use laravel::db::{self, col};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp};
use schemars::JsonSchema;
use serde::Serialize;

use crate::models::moderation::find_account;
use crate::models::{ApiKey, Role, SYSTEM_USERNAME, User};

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
    created_at: Timestamp,
    joined_at: Option<Timestamp>,
    terms_accepted_at: Option<Timestamp>,
    role: Role,
}

pub async fn find_contributor(
    username: &str,
) -> laravel::Result<Option<(Uuid, ContributorProfile)>> {
    // See ADR 0021.
    let row: Option<PublicContributor> = db::table("users")
        .select([
            "public_id",
            "username",
            "role",
            "created_at",
            "joined_at",
            "terms_accepted_at",
        ])
        // See ADR 0024.
        .filter(db::raw!("lower(username) = lower({username})"))
        .filter(col("terms_accepted_at").is_not_null() | col("username").eq(SYSTEM_USERNAME))
        .first()
        .await?;
    Ok(row.map(|row| {
        (
            row.public_id,
            ContributorProfile {
                username: row.username,
                created_at: display_time(
                    row.joined_at
                        .or(row.terms_accepted_at)
                        .unwrap_or(row.created_at),
                ),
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
    /// Their unrevoked keys, which whoever may ban them may also block
    pub api_keys: Vec<ModeratedApiKey>,
}

#[derive(Serialize, JsonSchema)]
pub struct ModeratedApiKey {
    pub id: String,
    pub name: String,
    pub prefix: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub blocked: bool,
    pub revoked: bool,
}

impl From<ApiKey> for ModeratedApiKey {
    fn from(key: ApiKey) -> Self {
        Self {
            id: key.id.to_string(),
            name: key.name,
            prefix: key.prefix,
            created_at: display_time(key.created_at),
            last_used_at: key.last_used_at.map(display_time),
            blocked: key.blocked_at.is_some(),
            revoked: key.revoked_at.is_some(),
        }
    }
}

#[derive(db::FromRow)]
struct ModerationRow {
    banned_by: Option<String>,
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
    let row: ModerationRow = db::table("users as u")
        .select([
            "banner.username as banned_by",
            "changer.username as role_changed_by",
        ])
        .left_join("users as banner", col("banner.id").eq(col("u.banned_by")))
        .left_join(
            "users as changer",
            col("changer.id").eq(col("u.role_changed_by")),
        )
        .filter(col("u.id").eq(target.id))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("The account went missing"))?;
    let api_keys = ApiKey::query()
        .filter(ApiKey::user_id.eq(target.id))
        .filter(ApiKey::revoked_at.is_null())
        .latest(ApiKey::id)
        .get()
        .await?
        .into_iter()
        .map(ModeratedApiKey::from)
        .collect();
    Ok(Some(ModerationResource {
        banned_at: target.banned_at.map(display_time),
        banned_by: row.banned_by,
        can_ban: viewer.may_ban(&target),
        role_changed_at: target.role_changed_at.map(display_time),
        role_changed_by: row.role_changed_by,
        role_options: Role::ALL
            .into_iter()
            .filter(|&role| viewer.may_change_role(&target, role))
            .collect(),
        in_review: target.review_passed_at.is_none(),
        can_change_standing: viewer.may_change_standing(&target),
        api_keys,
    }))
}

fn display_time(at: Timestamp) -> String {
    at.format("%Y-%m-%dT%H:%M:%SZ")
}
