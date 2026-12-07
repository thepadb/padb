// PROTOTYPE: Park, its Name History, Contributors and Revisions.
use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Contributor,
    TrustedContributor,
    Moderator,
    Admin,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DatePrecision {
    Year,
    Month,
    Day,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RecordType {
    Park,
}

#[model]
pub struct Contributor {
    pub id: Uuid,
    pub user_id: i64,
    pub username: String,
    pub role: Role,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model]
pub struct Park {
    pub id: Uuid,
    pub name: String,
    pub country: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model]
pub struct ParkName {
    pub id: i64,
    pub park_id: Uuid,
    pub position: i32,
    pub name: String,
    pub first_used_on: Option<Date>,
    pub first_used_precision: Option<DatePrecision>,
}

#[model]
pub struct Revision {
    pub id: Uuid,
    pub record_type: RecordType,
    pub record_id: Uuid,
    pub contributor_id: Uuid,
    pub schema_version: i32,
    pub changes: serde_json::Value,
    pub accepted_by: Option<Uuid>,
    pub accepted_at: Option<Timestamp>,
    pub superseded_fields: Json<Vec<String>>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Renames a Park: locks it, records a Revision and applies the change, all or nothing.
pub async fn rename_park(contributor: &Contributor, park_id: Uuid, name: &str) -> laravel::Result<Revision> {
    let contributor_id = contributor.id;
    let name = name.to_owned();
    db::transaction(async move |_| {
        let mut park = Park::query()
            .filter(Park::id.eq(park_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;

        let revision = create!(Revision {
            record_type: RecordType::Park,
            record_id: park.id,
            contributor_id: contributor_id,
            schema_version: 1,
            changes: serde_json::json!({ "name": { "from": park.name, "to": name } }),
            superseded_fields: Json(Vec::<String>::new()),
        })
        .await?;

        update!(park { name: name.clone() }).await?;
        Ok(revision)
    })
    .await
}
