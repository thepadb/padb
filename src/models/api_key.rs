use laravel::db;
use laravel::model::{create, model};
use laravel::str::{self, Uuid};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use super::User;

#[model]
pub struct ApiKey {
    pub id: Uuid,
    pub user_id: i64,
    pub name: String,
    pub prefix: String,
    pub hash: String,
    pub created_at: Timestamp,
    pub last_used_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
}

impl ApiKey {
    pub const MAX_ACTIVE: u64 = 5;
    const PREFIX_LENGTH: usize = 12;

    /// Returns the full key, which only its hash outlives, or `None` at the cap.
    pub async fn issue(user_id: i64, name: &str) -> laravel::Result<Option<String>> {
        db::transaction(async |_| {
            // Locks the owner, so two requests can't both take the last place.
            let owner = User::query()
                .filter(User::id.eq(user_id))
                .filter(User::email.is_not_null())
                .lock_for_update()
                .first()
                .await?;
            laravel::abort_unless(owner.is_some(), 403)?;
            let active = Self::query()
                .filter(Self::user_id.eq(user_id))
                .filter(Self::revoked_at.is_null())
                .count()
                .await?;
            if active >= Self::MAX_ACTIVE {
                return Ok(None);
            }
            let key = format!("padb_{}", str::random(40));
            create!(ApiKey {
                id: str::uuid7(),
                user_id: user_id,
                name: name,
                prefix: &key[..Self::PREFIX_LENGTH],
                hash: hex::encode(Sha256::digest(key.as_bytes())),
            })
            .await?;
            Ok(Some(key))
        })
        .await
    }
}
