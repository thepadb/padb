use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::model;
use laravel::str::Uuid;
use laravel::time::Timestamp;

/// The contributor terms version a Contributor must have accepted to edit. See ADR 0013
pub const CURRENT_TERMS_VERSION: &str = "2026-12-01";

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub public_id: Uuid,
    pub name: String,
    pub email: Option<String>,
    pub email_verified_at: Option<Timestamp>,
    pub username: Option<String>,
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
    pub fn has_completed_onboarding(&self) -> bool {
        self.terms_accepted_at.is_some() && self.username.is_some() && self.password.is_some()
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
