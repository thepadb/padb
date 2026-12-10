use laravel::db;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::Serialize;

use crate::models::Role;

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
