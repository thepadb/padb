use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::model;
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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

impl laravel_passkey::PasskeyAuthenticatable for User {
    fn passkey_display_name(&self) -> String {
        self.username
            .clone()
            .or_else(|| self.email.clone())
            .unwrap_or_else(|| self.id.to_string())
    }
}
