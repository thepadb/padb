//! Review of Pending Revisions: the queue Trusted Contributors and above read, Accepting, by Moderators and Admins,
//! and Rejecting, by Trusted Contributors and above or as a withdrawal by the Revision's own Contributor.
//! See ADR 0012 and ADR 0013

use std::collections::HashMap;

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use sqlx::types::Json as JsonColumn;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::ReviewThreshold;
use crate::auth::Caller;
use crate::contributor::{ContributorId, Onboarded, Role, SavingContributor};
use crate::error::{ApiError, ErrorBody, Forbidden};
use crate::parks::{self, Park, ParkId};
use crate::revision::{self, ParkChanges, RecordType, RevisionId, RevisionRecord, RevisionState};

/// Which Revisions a reviewer lists.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReviewList {
    /// Awaiting review, oldest first, so nobody waits longest
    Pending,
}

/// What a list of Revisions for review is narrowed and paged by. Read as text so a bad value gets a JSON error.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListRevisions {
    /// Which Revisions to list
    #[param(value_type = ReviewList, inline, required)]
    state: Option<String>,
    /// The `next` cursor from the previous page; leave out for the first page
    after: Option<String>,
    /// How many Revisions to return
    // utoipa takes only literals here; they match revision::MAX_LIMIT and revision::DEFAULT_LIMIT
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, default = 50)]
    limit: Option<String>,
}

/// Who made a Revision, and how their Revisions have fared, so a reviewer can judge how careful to be.
#[derive(Debug, Serialize, ToSchema)]
pub struct ContributorStanding {
    pub username: String,
    /// Their Revisions Accepted and not later Rejected
    pub accepted: i64,
    /// Their Revisions Rejected by someone else; withdrawn ones aren't counted
    pub rejected: i64,
    /// Whether their saves are Pending: they haven't passed review, or were returned to it. See ADR 0013
    pub in_review: bool,
}

/// A Revision as a reviewer sees it: what it changes, beside the record as it is now.
#[derive(Debug, Serialize, ToSchema)]
pub struct RevisionForReview {
    /// UUIDv7. See ADR 0008
    #[schema(value_type = Uuid)]
    pub id: RevisionId,
    pub record: RevisionRecord,
    pub contributor: ContributorStanding,
    /// When it was saved, in UTC, e.g. `2026-12-03T10:15:00Z`
    pub created_at: String,
    pub state: RevisionState,
    /// Each changed field's value before the save (`from`, null on creation) and the value it proposes (`to`); lists
    /// entry by entry. See ADR 0012
    pub changes: ParkChanges,
    /// The record as it is now; null when it has none, as for a Pending creation
    #[schema(required)]
    pub current: Option<Park>,
    /// The fields Accepting now would skip, as changed since it was made, named as the keys of `changes`. See ADR 0012
    pub superseded_fields: Vec<String>,
}

/// One page of Revisions for review.
#[derive(Debug, Serialize, ToSchema)]
pub struct RevisionForReviewPage {
    pub revisions: Vec<RevisionForReview>,
    /// Opaque; pass back as `after` for the next page. Null on the last page
    #[schema(required)]
    pub next: Option<String>,
}

/// What Accepting a Revision did.
#[derive(Debug, Serialize, ToSchema)]
pub struct AcceptedRevision {
    /// UUIDv7. See ADR 0008
    #[schema(value_type = Uuid)]
    pub id: RevisionId,
    /// Always `accepted`
    pub state: RevisionState,
    /// Fields not applied, as they'd changed since the Revision was made
    pub superseded_fields: Vec<String>,
}

/// The most characters a reason for Rejecting may have.
pub const MAX_REASON_LENGTH: usize = 500;

/// What Rejecting a Revision sends.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RevisionRejection {
    /// Why, shown to its Contributor and anyone else; left out or blank for none
    #[serde(default)]
    #[schema(max_length = 500)]
    pub reason: Option<String>,
}

/// What Rejecting a Revision did.
#[derive(Debug, Serialize, ToSchema)]
pub struct RejectedRevision {
    /// UUIDv7. See ADR 0008
    #[schema(value_type = Uuid)]
    pub id: RevisionId,
    /// Always `rejected`
    pub state: RevisionState,
}

/// Refuses with `409` a Revision whose `state`, as `revision.state` stores it, isn't Pending: it's been reviewed.
fn still_pending(state: &str) -> Result<(), ApiError> {
    if state != RevisionState::Pending.as_str() {
        return Err(ApiError::Conflict(
            None,
            "This Revision isn't Pending: it's been reviewed already.".to_owned(),
        ));
    }
    Ok(())
}

/// List Revisions for review
///
/// Pending Revisions, oldest first, each with its record, its Contributor and their counts, what it changes, and the
/// record as it is now. For Trusted Contributors and above. See ADR 0012 and ADR 0013
#[utoipa::path(
    get,
    path = "/revisions",
    params(ListRevisions),
    security(("bearer" = [])),
    responses(
        (status = 200, description = "A page of Revisions", body = RevisionForReviewPage),
        (status = 400, description = "The state, cursor or limit cannot be read", body = ErrorBody),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not review: `code` is `no_contributor` or `not_allowed`", body = ErrorBody),
    ),
)]
pub async fn list_revisions(
    State(db): State<PgPool>,
    caller: Caller,
    query: Result<Query<ListRevisions>, QueryRejection>,
) -> Result<Json<RevisionForReviewPage>, ApiError> {
    let Query(query) = query.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let ReviewList::Pending = match query.state.as_deref() {
        Some("pending") => ReviewList::Pending,
        state => {
            return Err(ApiError::BadRequest(format!(
                "state must be pending, not {state:?}"
            )));
        }
    };
    let after = revision::cursor(query.after)?;
    let limit = revision::limit(query.limit)?;
    let reviewer = Onboarded::find(&db, &caller).await?.ok_or_else(|| {
        ApiError::Forbidden(
            Forbidden::NoContributor,
            "Choose a username before you review.".to_owned(),
        )
    })?;
    reviewer.role.at_least(Role::TrustedContributor)?;

    // One more than the page holds, to learn whether another page follows. A Pending creation has no Park yet, so is
    // named from its Revision
    let mut rows = sqlx::query!(
        r#"SELECT r.id AS "id: RevisionId", r.record_type AS "record_type: RecordType", r.record_id,
             coalesce(p.name, r.changes -> 'name' ->> 'to') AS record_name,
             to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!",
             r.state, r.schema_version, r.changes AS "changes: JsonColumn<ParkChanges>", c.username,
             c.review_passed_at IS NULL AS "in_review!",
             (SELECT count(*) FROM revision mine
              WHERE mine.contributor_id = r.contributor_id AND mine.state = 'accepted') AS "accepted!",
             (SELECT count(*) FROM revision mine
              WHERE mine.contributor_id = r.contributor_id AND mine.state = 'rejected'
                  AND mine.rejected_by <> mine.contributor_id) AS "rejected!"
         FROM revision r
         JOIN contributor c ON c.id = r.contributor_id
         LEFT JOIN park p ON r.record_type = 'park' AND p.id = r.record_id
         WHERE r.state = 'pending' AND ($1::uuid IS NULL OR r.id > $1)
         ORDER BY r.id
         LIMIT $2"#,
        after as _,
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

    let ids: Vec<ParkId> = rows.iter().map(|row| ParkId::from(row.record_id)).collect();
    let mut db = db.acquire().await?;
    let mut current: HashMap<ParkId, Park> = parks::load_parks(&mut db, &ids).await?;
    let mut revisions = Vec::with_capacity(rows.len());
    for row in rows {
        revision::check_schema(row.id, row.schema_version)?;
        let id = ParkId::from(row.record_id);
        let current = current.remove(&id);
        let changes = row.changes.0;
        let superseded_fields = match &current {
            Some(park) => parks::superseded_fields(&mut db, row.id, id, park, &changes).await?,
            None => Vec::new(),
        };
        revisions.push(RevisionForReview {
            id: row.id,
            record: RevisionRecord {
                record_type: row.record_type,
                id: row.record_id,
                name: row.record_name,
            },
            contributor: ContributorStanding {
                username: row.username,
                accepted: row.accepted,
                rejected: row.rejected,
                in_review: row.in_review,
            },
            created_at: row.created_at,
            state: row.state.parse().map_err(ApiError::Internal)?,
            changes,
            current,
            superseded_fields,
        });
    }
    Ok(Json(RevisionForReviewPage { revisions, next }))
}

/// Accept a Revision
///
/// Applies a Pending Revision's `to` values field by field. Any field changed since it was made is skipped and listed
/// in `superseded_fields`; Status History, Name History and Areas each count as one field. A creation makes the record
/// with the IDs it holds. Writes a Change Feed entry when anything was applied. For Moderators and Admins, never on
/// their own Revisions. See ADR 0011, ADR 0012 and ADR 0013
#[utoipa::path(
    post,
    path = "/revisions/{id}/accept",
    params(("id" = Uuid, Path, description = "The Revision's ID")),
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The Revision, Accepted", body = AcceptedRevision),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not Accept it: `code` is `no_contributor`, `terms_outdated`, `banned`, `not_allowed` or `own_revision`", body = ErrorBody),
        (status = 404, description = "No Revision has this ID", body = ErrorBody),
        (status = 409, description = "It isn't Pending, or its record has since been removed", body = ErrorBody),
    ),
)]
pub async fn accept_revision(
    State(db): State<PgPool>,
    State(ReviewThreshold(threshold)): State<ReviewThreshold>,
    SavingContributor(reviewer, role): SavingContributor,
    Path(id): Path<Uuid>,
) -> Result<Json<AcceptedRevision>, ApiError> {
    role.at_least(Role::Moderator)?;
    let id = RevisionId::from(id);
    let mut tx = db.begin().await?;
    // Held until the Accept ends, so a second one waits, then finds it no longer Pending. The first Revision of a
    // record is its creation
    let found = sqlx::query!(
        r#"SELECT r.record_id, r.contributor_id AS "contributor_id: ContributorId", r.state, r.schema_version,
             r.changes AS "changes: JsonColumn<ParkChanges>",
             NOT EXISTS (
                 SELECT FROM revision earlier
                 WHERE earlier.record_type = r.record_type AND earlier.record_id = r.record_id AND earlier.id < r.id
             ) AS "creation!"
         FROM revision r WHERE r.id = $1
         FOR UPDATE OF r"#,
        id as _,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound("Revision"))?;
    if found.contributor_id == reviewer {
        return Err(ApiError::Forbidden(
            Forbidden::OwnRevision,
            "Someone else must review your Revisions.".to_owned(),
        ));
    }
    still_pending(&found.state)?;
    revision::check_schema(id, found.schema_version)?;
    let superseded = parks::accept_changes(
        &mut tx,
        id,
        ParkId::from(found.record_id),
        found.creation,
        found.changes.0,
    )
    .await?;
    // The clock, not the transaction's start, so it's when the Park's row was held. See parks::fields_changed_since
    sqlx::query!(
        "UPDATE revision SET accepted_by = $2, accepted_at = clock_timestamp(), superseded_fields = $3 WHERE id = $1",
        id as _,
        reviewer as _,
        &superseded,
    )
    .execute(&mut *tx)
    .await?;
    pass_review_at_threshold(&mut tx, found.contributor_id, threshold).await?;
    tx.commit().await?;
    Ok(Json(AcceptedRevision {
        id,
        state: RevisionState::Accepted,
        superseded_fields: superseded,
    }))
}

/// Reject a Revision
///
/// Rejects a Pending Revision, so it's never applied: it changes no record and writes no Change Feed entry. For
/// Trusted Contributors and above, or its own Contributor, Withdrawing it, whatever their role. An optional `reason` is
/// public. See ADR 0012 and ADR 0013
#[utoipa::path(
    post,
    path = "/revisions/{id}/reject",
    params(("id" = Uuid, Path, description = "The Revision's ID")),
    request_body = RevisionRejection,
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The Revision, Rejected", body = RejectedRevision),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not Reject it: `code` is `no_contributor`, `terms_outdated`, `banned` or `not_allowed`", body = ErrorBody),
        (status = 404, description = "No Revision has this ID", body = ErrorBody),
        (status = 409, description = "It isn't Pending", body = ErrorBody),
        (status = 422, description = "The reason is too long; `field` is `reason`", body = ErrorBody),
    ),
)]
pub async fn reject_revision(
    State(db): State<PgPool>,
    SavingContributor(contributor, role): SavingContributor,
    Path(id): Path<Uuid>,
    sent: Result<Json<RevisionRejection>, JsonRejection>,
) -> Result<Json<RejectedRevision>, ApiError> {
    let Json(RevisionRejection { reason }) = sent?;
    let id = RevisionId::from(id);
    let reason = reason
        .map(|reason| reason.trim().to_owned())
        .filter(|reason| !reason.is_empty());
    if reason
        .as_ref()
        .is_some_and(|reason| reason.chars().count() > MAX_REASON_LENGTH)
    {
        return Err(ApiError::InvalidField(
            "reason",
            format!("Use at most {MAX_REASON_LENGTH} characters."),
        ));
    }
    let mut tx = db.begin().await?;
    // Held until the Reject ends, so a concurrent Accept or Reject waits, then finds it no longer Pending
    let found = sqlx::query!(
        r#"SELECT contributor_id AS "contributor_id: ContributorId", state FROM revision WHERE id = $1 FOR UPDATE"#,
        id as _,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound("Revision"))?;
    // Its own Contributor may Withdraw it, whatever their role
    if found.contributor_id != contributor {
        role.at_least(Role::TrustedContributor)?;
    }
    // Rejecting an Accepted Revision sets its fields back, which this doesn't do yet
    still_pending(&found.state)?;
    sqlx::query!(
        "UPDATE revision SET rejected_by = $2, rejected_at = clock_timestamp(), rejected_reason = $3 WHERE id = $1",
        id as _,
        contributor as _,
        reason,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(RejectedRevision {
        id,
        state: RevisionState::Rejected,
    }))
}

/// Passes `contributor` through review if they're in it and their Revisions Accepted and not later Rejected, less
/// those Rejected by someone else, now reach `threshold`. See ADR 0013
async fn pass_review_at_threshold(
    tx: &mut sqlx::PgConnection,
    contributor: ContributorId,
    threshold: i64,
) -> Result<(), ApiError> {
    // Held until the Accept ends, so a concurrent Accept of their Revisions counts once this one's is in
    sqlx::query!(
        "SELECT FROM contributor WHERE id = $1 FOR UPDATE",
        contributor as _,
    )
    .execute(&mut *tx)
    .await?;
    // Counted as the queue's ContributorStanding counts them
    sqlx::query!(
        "UPDATE contributor SET review_passed_at = now()
         WHERE id = $1 AND review_passed_at IS NULL
             AND (SELECT count(*) FILTER (WHERE state = 'accepted')
                      - count(*) FILTER (WHERE state = 'rejected' AND rejected_by <> contributor_id)
                  FROM revision WHERE contributor_id = $1) >= $2",
        contributor as _,
        threshold,
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}
