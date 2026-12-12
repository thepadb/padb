use laravel::db;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::Serialize;

use crate::models::RecordType;

#[derive(Serialize, JsonSchema)]
pub struct RevisionRecord {
    #[serde(rename = "type")]
    record_type: RecordType,
    id: String,
    name: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct RevisionResource {
    id: String,
    record: RevisionRecord,
    author: String,
    created_at: String,
    state: &'static str,
    withdrawn: bool,
    rejected_reason: Option<String>,
    superseded_fields: Vec<String>,
    erased_at: Option<String>,
    erased_by: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct RevisionPage {
    pub revisions: Vec<RevisionResource>,
    pub next: Option<String>,
}

#[derive(db::FromRow)]
struct PublicRevision {
    id: Uuid,
    author: String,
    created_at: String,
}

pub async fn list_park_revisions(
    id: Uuid,
    name: &str,
    after: Option<Uuid>,
    limit: u64,
) -> laravel::Result<RevisionPage> {
    let limit_plus_one = (limit + 1) as i64;
    let mut rows: Vec<PublicRevision> = db::query!(
        "SELECT id, author, to_char(created_at, 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM public_revisions
         WHERE record_type = 'park' AND record_id = {id}
           AND ({after}::uuid IS NULL OR id < {after})
         ORDER BY id DESC LIMIT {limit_plus_one}"
    )
    .select_as()
    .await?;
    let has_more = rows.len() as u64 > limit;
    rows.truncate(limit as usize);
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|row| row.id.to_string());
    let revisions = rows
        .into_iter()
        .map(|row| RevisionResource {
            id: row.id.to_string(),
            record: RevisionRecord {
                record_type: RecordType::Park,
                id: id.to_string(),
                name: Some(name.to_owned()),
            },
            author: row.author,
            created_at: row.created_at,
            state: "accepted",
            withdrawn: false,
            rejected_reason: None,
            superseded_fields: Vec::new(),
            erased_at: None,
            erased_by: None,
        })
        .collect();
    Ok(RevisionPage { revisions, next })
}
