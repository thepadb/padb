use laravel::db;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::Serialize;

use crate::models::{RecordType, RevisionState};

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
    state: RevisionState,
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
    record_type: RecordType,
    record_id: Uuid,
    name: Option<String>,
    author: String,
    created_at: String,
    state: RevisionState,
    withdrawn: bool,
    rejected_reason: Option<String>,
    #[db(json)]
    superseded_fields: Vec<String>,
    erased_at: Option<String>,
    erased_by: Option<String>,
}

pub enum RevisionScope {
    Park(Uuid),
    Contributor(Uuid),
    Mine {
        user: i64,
        record: Option<Uuid>,
        state: Option<String>,
    },
}

pub async fn list_revisions(
    scope: RevisionScope,
    after: Option<Uuid>,
    limit: u64,
) -> laravel::Result<RevisionPage> {
    let limit_plus_one = (limit + 1) as i64;
    let mut rows: Vec<PublicRevision> = match scope {
        RevisionScope::Mine {
            user,
            record,
            state,
        } => {
            db::query!(
                "SELECT r.id, r.record_type, r.record_id,
                    coalesce(p.name, own.changes -> 'name' ->> 'to') AS name, r.author,
                    to_char(r.created_at, 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                    r.state, r.withdrawn, r.rejected_reason, r.superseded_fields,
                    to_char(r.erased_at, 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS erased_at, r.erased_by
             FROM revisions own JOIN public_revisions r ON r.id = own.id
             LEFT JOIN parks p ON r.record_id = p.id
             WHERE own.contributor_id = {user}
                AND ({record}::uuid IS NULL OR r.record_id = {record})
                AND ({state}::text IS NULL OR r.state = {state})
                AND ({after}::uuid IS NULL OR r.id < {after})
             ORDER BY r.id DESC LIMIT {limit_plus_one}"
            )
            .select_as()
            .await?
        }
        scope => {
            let (park, contributor) = match scope {
                RevisionScope::Park(id) => (Some(id), None),
                RevisionScope::Contributor(id) => (None, Some(id)),
                RevisionScope::Mine { .. } => unreachable!(),
            };
            db::query!(
                "SELECT r.id, r.record_type, r.record_id, coalesce(p.name, r.former_name) AS name, r.author,
                        to_char(r.created_at, 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                        r.state, r.withdrawn, r.rejected_reason, r.superseded_fields,
                        to_char(r.erased_at, 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS erased_at, r.erased_by
                 FROM public_revisions r LEFT JOIN parks p ON r.record_id = p.id
                 WHERE ({park}::uuid IS NULL OR r.record_id = {park})
                   AND ({contributor}::uuid IS NULL OR r.author_public_id = {contributor})
                   AND EXISTS (SELECT FROM public_revisions creation
                       WHERE creation.record_id = r.record_id AND creation.was_accepted)
                   AND ({after}::uuid IS NULL OR r.id < {after})
                 ORDER BY r.id DESC LIMIT {limit_plus_one}"
            )
            .select_as()
            .await?
        }
    };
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
                record_type: row.record_type,
                id: row.record_id.to_string(),
                name: row.name,
            },
            author: row.author,
            created_at: row.created_at,
            state: row.state,
            withdrawn: row.withdrawn,
            rejected_reason: row.rejected_reason,
            superseded_fields: row.superseded_fields,
            erased_at: row.erased_at,
            erased_by: row.erased_by,
        })
        .collect();
    Ok(RevisionPage { revisions, next })
}

pub async fn park_removed_at(id: Uuid) -> laravel::Result<Option<String>> {
    db::query!(
        "SELECT to_char(rejected_at, 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS removed_at
         FROM public_revisions WHERE record_type = 'park' AND record_id = {id}
             AND was_accepted AND rejected_at IS NOT NULL
         ORDER BY id LIMIT 1"
    )
    .scalar()
    .await
}
