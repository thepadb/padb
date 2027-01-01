use std::collections::HashMap;

use laravel::db::{self, Json, col};
use laravel::model::model;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp};
use schemars::JsonSchema;
use serde::Serialize;

use crate::models::{RecordType, Revision, RevisionState};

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
    /// Not exposed after the record is Deleted.
    author: Option<String>,
    /// Not exposed after the record is Deleted.
    created_at: Option<String>,
    state: RevisionState,
    withdrawn: bool,
    rejected_reason: Option<String>,
    /// Fields not applied, as a later Revision had already changed them. Each of a Park's Areas is a field of its own,
    /// `areas.<id>`; Revisions Accepted before they were judged one by one name them all as `areas`.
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
struct RevisionRow {
    id: Uuid,
    record_type: RecordType,
    record_id: Uuid,
    former_name: Option<String>,
    author: String,
    created_at: Timestamp,
    state: RevisionState,
    withdrawn: bool,
    rejected_reason: Option<String>,
    #[db(json)]
    superseded_fields: Vec<String>,
    erased_at: Option<Timestamp>,
    erased_by: Option<String>,
}

#[model(table = "public_revisions")]
struct PublicRevision {
    id: Uuid,
    record_type: RecordType,
    record_id: Uuid,
    created_at: Timestamp,
    author: String,
    author_public_id: Uuid,
    state: RevisionState,
    rejected_reason: Option<String>,
    superseded_fields: Json<Vec<String>>,
    erased_at: Option<Timestamp>,
    erased_by: Option<String>,
    withdrawn: bool,
    was_accepted: bool,
    rejected_at: Option<Timestamp>,
    former_name: Option<String>,
}

pub enum RevisionScope {
    Record(RecordType, Uuid),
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
    // See ADR 0012.
    let mut query = db::table("public_revisions as r")
        .select([
            "r.id",
            "r.record_type",
            "r.record_id",
            "r.author",
            "r.created_at",
            "r.state",
            "r.withdrawn",
            "r.rejected_reason",
            "r.superseded_fields",
            "r.erased_at",
            "r.erased_by",
            "r.former_name",
        ])
        .order_by(col("r.id").desc())
        .limit(limit + 1);
    if let Some(after) = after {
        query = query.filter(col("r.id").lt(after));
    }
    let mine = matches!(scope, RevisionScope::Mine { .. });
    query = match scope {
        RevisionScope::Mine {
            user,
            record,
            state,
        } => {
            query = query
                .join("revisions as own", col("own.id").eq(col("r.id")))
                .filter(col("own.contributor_id").eq(user));
            if let Some(record) = record {
                query = query.filter(col("r.record_id").eq(record));
            }
            if let Some(state) = state {
                query = query.filter(if state == "rejected" {
                    col("r.state").eq(RevisionState::Rejected) | col("r.erased_at").is_not_null()
                } else {
                    col("r.state").eq(state) & col("r.erased_at").is_null()
                });
            }
            query
        }
        scope => {
            let query = match scope {
                RevisionScope::Record(record_type, id) => query
                    .filter(col("r.record_type").eq(record_type))
                    .filter(col("r.record_id").eq(id)),
                RevisionScope::Contributor(id) => query.filter(col("r.author_public_id").eq(id)),
                RevisionScope::Mine { .. } => unreachable!(),
            };
            query.filter(db::exists(
                db::table("public_revisions as creation")
                    .filter(col("creation.record_type").eq(col("r.record_type")))
                    .filter(col("creation.record_id").eq(col("r.record_id")))
                    .filter(col("creation.was_accepted").eq(true)),
            ))
        }
    };
    let mut rows: Vec<RevisionRow> = query.get().await?;
    let has_more = rows.len() as u64 > limit;
    rows.truncate(limit as usize);
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|row| row.id.to_string());
    let revisions = rows_to_resources(rows, mine).await?;
    Ok(RevisionPage { revisions, next })
}

/// Loads every public Revision in ID order for public data Dumps. See ADR 0011 and ADR 0012.
pub async fn dump_revisions() -> laravel::Result<Vec<RevisionResource>> {
    let rows: Vec<RevisionRow> = db::table("public_revisions as r")
        .select([
            "r.id",
            "r.record_type",
            "r.record_id",
            "r.author",
            "r.created_at",
            "r.state",
            "r.withdrawn",
            "r.rejected_reason",
            "r.superseded_fields",
            "r.erased_at",
            "r.erased_by",
            "r.former_name",
        ])
        .filter(db::exists(
            db::table("public_revisions as creation")
                .filter(col("creation.record_type").eq(col("r.record_type")))
                .filter(col("creation.record_id").eq(col("r.record_id")))
                .filter(col("creation.was_accepted").eq(true)),
        ))
        .order_by(col("r.id"))
        .get()
        .await?;
    rows_to_resources(rows, false).await
}

async fn rows_to_resources(
    rows: Vec<RevisionRow>,
    mine: bool,
) -> laravel::Result<Vec<RevisionResource>> {
    let names =
        RecordType::current_names(rows.iter().map(|row| (row.record_type, row.record_id))).await?;
    let mut proposed_names = HashMap::new();
    if mine {
        let ids: Vec<_> = rows
            .iter()
            .filter(|row| {
                row.erased_at.is_none() && !names.contains_key(&(row.record_type, row.record_id))
            })
            .map(|row| row.id)
            .collect();
        if !ids.is_empty() {
            for revision in Revision::query().find_many(ids).await? {
                if revision.erased_at.is_none() {
                    proposed_names.insert(revision.id, revision.describe()?.proposed_name);
                }
            }
        }
    }
    Ok(rows
        .into_iter()
        .map(|row| {
            let erased = row.erased_at.is_some();
            let name = if erased {
                None
            } else {
                names
                    .get(&(row.record_type, row.record_id))
                    .cloned()
                    .or_else(|| {
                        if mine {
                            proposed_names.remove(&row.id).flatten()
                        } else {
                            row.former_name
                        }
                    })
            };
            RevisionResource {
                id: row.id.to_string(),
                record: RevisionRecord {
                    record_type: row.record_type,
                    id: row.record_id.to_string(),
                    name,
                },
                author: (!erased).then_some(row.author),
                created_at: (!erased).then(|| revision_time(row.created_at)),
                state: if erased {
                    RevisionState::Rejected
                } else {
                    row.state
                },
                withdrawn: !erased && row.withdrawn,
                rejected_reason: row.rejected_reason,
                superseded_fields: if erased {
                    Vec::new()
                } else {
                    row.superseded_fields
                },
                erased_at: row.erased_at.map(revision_time),
                erased_by: row.erased_by,
            }
        })
        .collect())
}

// See ADR 0012.
pub async fn record_removed_at(
    record_type: RecordType,
    id: Uuid,
) -> laravel::Result<Option<String>> {
    Ok(PublicRevision::query()
        .filter(PublicRevision::record_type.eq(record_type))
        .filter(PublicRevision::record_id.eq(id))
        .filter(PublicRevision::was_accepted.eq(true))
        .filter(PublicRevision::rejected_at.is_not_null())
        .order_by(PublicRevision::id)
        .first()
        .await?
        .and_then(|revision| revision.rejected_at)
        .map(revision_time))
}

pub(super) fn revision_time(at: Timestamp) -> String {
    at.format("%Y-%m-%dT%H:%M:%SZ")
}
