use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::model;
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    Enum,
    JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Contributor,
    TrustedContributor,
    Moderator,
    Admin,
}

impl Role {
    pub const ALL: [Self; 4] = [
        Self::Contributor,
        Self::TrustedContributor,
        Self::Moderator,
        Self::Admin,
    ];
}

impl FromStr for Role {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "contributor" => Ok(Self::Contributor),
            "trusted_contributor" => Ok(Self::TrustedContributor),
            "moderator" => Ok(Self::Moderator),
            "admin" => Ok(Self::Admin),
            _ => Err(()),
        }
    }
}

/// The contributor terms version a Contributor must have accepted to edit. See ADR 0013
pub const CURRENT_TERMS_VERSION: &str = "2026-12-01";
pub const SYSTEM_USERNAME: &str = "system";
pub const DELETED_USERNAME_PREFIX: &str = "deleted-";

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub public_id: Uuid,
    pub name: String,
    pub email: Option<String>,
    pub email_verified_at: Option<Timestamp>,
    pub username: Option<String>,
    #[default]
    pub role: Role,
    pub joined_at: Option<Timestamp>,
    pub review_passed_at: Option<Timestamp>,
    pub banned_at: Option<Timestamp>,
    pub banned_by: Option<i64>,
    pub role_changed_at: Option<Timestamp>,
    pub role_changed_by: Option<i64>,
    pub terms_accepted_at: Option<Timestamp>,
    pub terms_version: Option<String>,
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[default]
    #[serde(skip)]
    pub session_version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl User {
    pub async fn system() -> laravel::Result<Self> {
        Self::query()
            .filter(Self::username.eq(SYSTEM_USERNAME))
            .first()
            .await?
            .ok_or_else(|| laravel::Error::msg("The system Contributor is missing"))
    }

    pub fn has_completed_onboarding(&self) -> bool {
        self.terms_accepted_at.is_some() && self.username.is_some() && self.password.is_some()
    }

    pub fn is_contributor(&self) -> bool {
        self.email.is_some() && self.has_completed_onboarding()
    }

    pub fn can_review(&self) -> bool {
        self.is_contributor() && self.role != Role::Contributor
    }

    pub fn can_accept(&self) -> bool {
        self.is_contributor() && self.role >= Role::Moderator
    }

    // See ADR 0013.
    pub fn may_moderate(&self) -> bool {
        self.can_accept() && !self.needs_terms() && self.banned_at.is_none()
    }

    pub fn may_ban(&self, target: &Self) -> bool {
        self.may_moderate()
            && self.id != target.id
            && (self.role == Role::Admin || target.role < Role::Moderator)
    }

    pub fn may_change_role(&self, target: &Self, role: Role) -> bool {
        self.may_moderate()
            && self.id != target.id
            && (self.role == Role::Admin
                || (target.role < Role::Moderator && role < Role::Moderator))
    }

    pub fn may_change_standing(&self, target: &Self) -> bool {
        self.may_moderate() && self.id != target.id
    }

    /// Whether this onboarded Contributor accepted older contributor terms, so must accept the current ones to edit.
    pub fn needs_terms(&self) -> bool {
        self.has_completed_onboarding()
            && self.terms_version.as_deref() != Some(CURRENT_TERMS_VERSION)
    }
}

impl laravel_passkey::PasskeyAuthenticatable for User {
    fn passkey_display_name(&self) -> String {
        self.username
            .clone()
            .or_else(|| self.email.clone())
            .unwrap_or_else(|| self.id.to_string())
    }
}
