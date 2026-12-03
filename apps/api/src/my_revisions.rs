//! A Contributor's own Revisions, so they can follow what review made of them. See ADR 0012 and ADR 0013

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::auth::Caller;
use crate::contributor::Onboarded;
use crate::error::{ApiError, ErrorBody, Forbidden};
use crate::revision::{RecordType, RevisionId, RevisionState};

/// How many Revisions a page holds when no `limit` is given.
const DEFAULT_LIMIT: i64 = 50;
/// The most Revisions a page may hold.
const MAX_LIMIT: i64 = 100;

/// What a list of your Revisions is narrowed and paged by. Read as text so a bad value gets a JSON error.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListMyRevisions {
    /// The `next` cursor from the previous page; leave out for the first page
    after: Option<String>,
    /// How many Revisions to return
    // utoipa takes only literals here; they match MAX_LIMIT and DEFAULT_LIMIT
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, default = 50)]
    limit: Option<String>,
    /// Only Revisions of this record
    #[param(value_type = Option<Uuid>)]
    record_id: Option<String>,
    /// Only Revisions in this state
    #[param(value_type = Option<RevisionState>)]
    state: Option<String>,
}

/// `ListMyRevisions` once read.
struct Narrowing {
    after: Option<RevisionId>,
    limit: i64,
    record_id: Option<Uuid>,
    state: Option<RevisionState>,
}

impl ListMyRevisions {
    /// Refuses cursors, limits, record IDs and states that cannot be read.
    fn validate(self) -> Result<Narrowing, ApiError> {
        // A cursor is the last listed Revision's ID, which orders by creation. See ADR 0008
        let after = self
            .after
            .map(|cursor| {
                RevisionId::parse(&cursor)
                    .map_err(|_| ApiError::BadRequest(format!("{cursor:?} is not a cursor")))
            })
            .transpose()?;
        let limit = match self.limit {
            None => DEFAULT_LIMIT,
            Some(limit) => limit
                .parse()
                .ok()
                .filter(|limit| (1..=MAX_LIMIT).contains(limit))
                .ok_or_else(|| {
                    ApiError::BadRequest(format!(
                        "limit must be a whole number from 1 to {MAX_LIMIT}, not {limit:?}"
                    ))
                })?,
        };
        let record_id = self
            .record_id
            .map(|id| {
                Uuid::parse_str(&id)
                    .map_err(|_| ApiError::BadRequest(format!("{id:?} is not a record ID")))
            })
            .transpose()?;
        let state = self
            .state
            .map(|state| state.parse().map_err(ApiError::BadRequest))
            .transpose()?;
        Ok(Narrowing {
            after,
            limit,
            record_id,
            state,
        })
    }
}

/// The record a Revision saves.
#[derive(Debug, Serialize, ToSchema)]
pub struct RevisionRecord {
    #[serde(rename = "type")]
    pub record_type: RecordType,
    pub id: Uuid,
    /// Its name now; with no current record, such as a Pending creation, the name this Revision gave it, if it gave one
    #[schema(required)]
    pub name: Option<String>,
}

/// One of your Revisions and what review made of it.
#[derive(Debug, Serialize, ToSchema)]
pub struct MyRevision {
    /// UUIDv7. See ADR 0008
    #[schema(value_type = Uuid)]
    pub id: RevisionId,
    pub record: RevisionRecord,
    /// When it was saved, in UTC, e.g. `2026-12-03T10:15:00Z`
    pub created_at: String,
    pub state: RevisionState,
    /// Why it was Rejected, if a reason was given; public
    #[schema(required)]
    pub rejected_reason: Option<String>,
    /// Fields not applied on Accepting, as a later Revision had already changed them
    pub superseded_fields: Vec<String>,
}

/// One page of your Revisions, newest first.
#[derive(Debug, Serialize, ToSchema)]
pub struct MyRevisionPage {
    pub revisions: Vec<MyRevision>,
    /// Opaque; pass back as `after` for the next page. Null on the last page
    #[schema(required)]
    pub next: Option<String>,
}

/// List your Revisions
///
/// Every Revision you've saved, newest first, with its state, any reason it was Rejected and any fields Superseded.
/// Anyone onboarded may, whatever their terms or ban. See ADR 0012 and ADR 0013
#[utoipa::path(
    get,
    path = "/contributors/me/revisions",
    params(ListMyRevisions),
    security(("bearer" = [])),
    responses(
        (status = 200, description = "A page of your Revisions", body = MyRevisionPage),
        (status = 400, description = "The cursor, limit, record ID or state cannot be read", body = ErrorBody),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You haven't onboarded: `code` is `no_contributor`", body = ErrorBody),
    ),
)]
pub async fn list_my_revisions(
    State(db): State<PgPool>,
    caller: Caller,
    query: Result<Query<ListMyRevisions>, QueryRejection>,
) -> Result<Json<MyRevisionPage>, ApiError> {
    let Query(query) = query.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let Narrowing {
        after,
        limit,
        record_id,
        state,
    } = query.validate()?;
    let contributor = Onboarded::find(&db, &caller)
        .await?
        .ok_or_else(|| {
            ApiError::Forbidden(
                Forbidden::NoContributor,
                "Choose a username before you edit.".to_owned(),
            )
        })?
        .id;
    // One more than the page holds, to learn whether another page follows. A Pending creation has no Park yet, so is
    // named from its Revision
    let mut rows = sqlx::query!(
        r#"SELECT r.id AS "id: RevisionId", r.record_type AS "record_type: RecordType", r.record_id,
             coalesce(p.name, r.changes -> 'name' ->> 'to') AS record_name,
             to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!",
             r.state, r.rejected_reason, r.superseded_fields
         FROM revision r
         LEFT JOIN park p ON r.record_type = 'park' AND p.id = r.record_id
         WHERE r.contributor_id = $1
             AND ($2::uuid IS NULL OR r.id < $2)
             AND ($3::uuid IS NULL OR r.record_id = $3)
             AND ($4::text IS NULL OR r.state = $4)
         ORDER BY r.id DESC
         LIMIT $5"#,
        contributor as _,
        after as _,
        record_id,
        state.map(RevisionState::as_str),
        limit + 1,
    )
    .fetch_all(&db)
    .await?;
    let next = if rows.len() as i64 > limit {
        rows.truncate(limit as usize);
        rows.last().map(|revision| revision.id.to_string())
    } else {
        None
    };
    let revisions = rows
        .into_iter()
        .map(|row| {
            Ok(MyRevision {
                id: row.id,
                record: RevisionRecord {
                    record_type: row.record_type,
                    id: row.record_id,
                    name: row.record_name,
                },
                created_at: row.created_at,
                state: row.state.parse().map_err(ApiError::Internal)?,
                rejected_reason: row.rejected_reason,
                superseded_fields: row.superseded_fields,
            })
        })
        .collect::<Result<_, ApiError>>()?;
    Ok(Json(MyRevisionPage { revisions, next }))
}
