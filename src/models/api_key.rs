use laravel::db;
use laravel::model::{create, model};
use laravel::prelude::*;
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
    pub blocked_at: Option<Timestamp>,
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
                hash: digest(&key),
            })
            .await?;
            Ok(Some(key))
        })
        .await
    }

    /// The Contributor who owns `key`, noting that it was used, or `None` if it doesn't work.
    pub async fn authenticate(key: &str) -> laravel::Result<Option<i64>> {
        let Some(found) = Self::query()
            .filter(Self::hash.eq(digest(key)))
            .filter(Self::revoked_at.is_null())
            .filter(Self::blocked_at.is_null())
            .first()
            .await?
        else {
            return Ok(None);
        };
        let allowed = User::query()
            .filter(User::id.eq(found.user_id))
            .filter(User::banned_at.is_null())
            .exists()
            .await?;
        if !allowed {
            return Ok(None);
        }
        let stale = Timestamp::from(laravel::now() - 1.minutes());
        if found.last_used_at.is_none_or(|used| used <= stale) {
            Self::query()
                .filter(Self::id.eq(found.id))
                .update()
                .last_used_at(laravel::now())
                .await?;
        }
        Ok(Some(found.user_id))
    }

    /// The prefix in `reported`, however it was copied, never more of the key than that.
    pub fn prefix_of(reported: &str) -> String {
        let start: String = reported.trim().chars().take(Self::PREFIX_LENGTH).collect();
        start.trim_end().to_owned()
    }

    /// The keys, revoked ones included, with this prefix.
    pub async fn with_prefix(prefix: &str) -> laravel::Result<Vec<Self>> {
        Ok(Self::query()
            .filter(Self::prefix.eq(prefix))
            .latest(Self::id)
            .get()
            .await?
            .into_iter()
            .collect())
    }

    /// Blocks or unblocks `owner`'s unrevoked key, saying whether that changed it, or `None` if they have no such key.
    pub async fn set_blocked(id: Uuid, owner: i64, blocked: bool) -> laravel::Result<Option<bool>> {
        let Some(key) = Self::query()
            .filter(Self::id.eq(id))
            .filter(Self::user_id.eq(owner))
            .filter(Self::revoked_at.is_null())
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(None);
        };
        if key.blocked_at.is_some() == blocked {
            return Ok(Some(false));
        }
        Self::query()
            .filter(Self::id.eq(id))
            .update()
            .blocked_at(blocked.then(laravel::now))
            .await?;
        Ok(Some(true))
    }
}

fn digest(key: &str) -> String {
    hex::encode(Sha256::digest(key.as_bytes()))
}
