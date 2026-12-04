//! Review of Revisions: the queue of Pending ones and the lists of recent Accepted and Rejected ones Trusted
//! Contributors and above read, Accepting, by Moderators and Admins, and Rejecting, by Trusted Contributors and above
//! or as a withdrawal by a Pending Revision's own Contributor. See ADR 0012 and ADR 0013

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReviewList {
    /// Awaiting review, oldest first, so nobody waits longest
    Pending,
    /// Accepted and not Rejected, most recently Accepted first, so bad edits that went live are spotted
    Accepted,
    /// Rejected, except Withdrawals, most recently Rejected first, so reviewers see each other's Rejections and why
    Rejected,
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
    /// Their Revisions Rejected, except those they Withdrew
    pub rejected: i64,
    /// Whether their saves are Pending: they haven't passed review, or were returned to it. See ADR 0013
    pub in_review: bool,
    /// Whether they have an account, so can be promoted or Demoted: not the system Contributor, nor a
    /// deleted one
    pub has_account: bool,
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
    /// When it was Accepted, in UTC; null while Pending
    #[schema(required)]
    pub accepted_at: Option<String>,
    pub state: RevisionState,
    /// Each changed field's value before the save (`from`, null on creation) and the value it proposes (`to`); lists
    /// entry by entry. See ADR 0012
    pub changes: ParkChanges,
    /// The record as it is now; null when it has none, as for a Pending creation
    #[schema(required)]
    pub current: Option<Park>,
    /// Named as the keys of `changes`: for a Pending Revision, the fields Accepting now would skip, as changed since it
    /// was made; for an Accepted one, those it skipped when Accepted, so never applied. See ADR 0012
    pub superseded_fields: Vec<String>,
    /// For an Accepted Revision, the fields Rejecting now would leave as they are, as changed since, named as the keys
    /// of `changes`; empty for a Pending one, and for a creation. See ADR 0012
    pub kept_fields: Vec<String>,
    /// When it was Rejected, in UTC; null unless Rejected
    #[schema(required)]
    pub rejected_at: Option<String>,
    /// Why it was Rejected, public; null when no reason was given. Once erased by an Admin Delete, the Delete's reason,
    /// kept on its record's creation. See ADR 0003
    #[schema(required)]
    pub rejected_reason: Option<String>,
    /// The username of who Rejected it, as `ContributorStanding` gives one, `deleted-…` for a deleted account; null
    /// unless Rejected
    #[schema(required)]
    pub rejected_by: Option<String>,
    /// When an Admin Delete of its record erased it, in UTC, leaving `changes` empty; null unless erased. See ADR 0003
    #[schema(required)]
    pub erased_at: Option<String>,
}

/// A Revision listed for review, as read before its record is.
struct ReviewRow {
    id: RevisionId,
    record_type: RecordType,
    record_id: Uuid,
    record_name: Option<String>,
    created_at: String,
    accepted_at: Option<String>,
    state: String,
    schema_version: i32,
    changes: JsonColumn<ParkChanges>,
    superseded_fields: Vec<String>,
    creation: bool,
    rejected_at: Option<String>,
    rejected_reason: Option<String>,
    rejected_by: Option<String>,
    kept_fields: Vec<String>,
    erased_at: Option<String>,
    username: String,
    in_review: bool,
    has_account: bool,
    accepted: i64,
    rejected: i64,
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
    /// For an Accepted Revision, the fields not set back, as they'd changed since; empty for a Pending one
    pub kept_fields: Vec<String>,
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
/// Pending Revisions, oldest first, recent Accepted ones, most recently Accepted first, or recent Rejected ones, most
/// recently Rejected first, leaving out Withdrawals, each with its record, its Contributor and their counts, what it
/// changes, and the record as it is now. A Rejected one says who Rejected it, when and why; one erased by an Admin
/// Delete changes nothing, and gives the Delete's reason. Pending and Accepted ones erased by an Admin Delete aren't
/// listed, as nothing in them can be reviewed. For Trusted Contributors and above. See ADR 0003, ADR 0012
/// and ADR 0013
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
    let list = match query.state.as_deref() {
        Some("pending") => ReviewList::Pending,
        Some("accepted") => ReviewList::Accepted,
        Some("rejected") => ReviewList::Rejected,
        state => {
            return Err(ApiError::BadRequest(format!(
                "state must be pending, accepted or rejected, not {state:?}"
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
    // named from its Revision. Each list has a query of its own, so each uses its own index. Pending and Accepted
    // leave out Revisions an Admin Delete erased, as nothing in them can be reviewed; Rejected lists them. See ADR 0003
    let mut rows = match list {
        ReviewList::Pending => {
            sqlx::query_as!(
                ReviewRow,
                r#"SELECT r.id AS "id: RevisionId", r.record_type AS "record_type: RecordType", r.record_id,
             coalesce(p.name, r.changes -> 'name' ->> 'to') AS record_name,
             to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!",
             to_char(r.accepted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS accepted_at,
             r.state, r.schema_version, r.changes AS "changes: JsonColumn<ParkChanges>", r.superseded_fields,
             NOT EXISTS (
                 SELECT FROM revision earlier
                 WHERE earlier.record_type = r.record_type AND earlier.record_id = r.record_id AND earlier.id < r.id
             ) AS "creation!",
             to_char(r.rejected_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS rejected_at,
             CASE WHEN r.erased_at IS NULL THEN r.rejected_reason ELSE (
                 SELECT creation.rejected_reason FROM revision creation
                 WHERE creation.record_type = r.record_type AND creation.record_id = r.record_id
                 ORDER BY creation.id LIMIT 1
             ) END AS rejected_reason,
             rejecter.username AS "rejected_by?", r.kept_fields,
             to_char(r.erased_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS erased_at,
             c.username, c.review_passed_at IS NULL AS "in_review!",
             c.auth_user_id IS NOT NULL AS "has_account!",
             (SELECT count(*) FROM revision mine
              WHERE mine.contributor_id = r.contributor_id AND mine.state = 'accepted') AS "accepted!",
             (SELECT count(*) FROM revision mine
              WHERE mine.contributor_id = r.contributor_id AND mine.state = 'rejected'
                  AND NOT (mine.accepted_at IS NULL AND mine.rejected_by = mine.contributor_id)) AS "rejected!"
         FROM revision r
         JOIN contributor c ON c.id = r.contributor_id
         LEFT JOIN contributor rejecter ON rejecter.id = r.rejected_by
         LEFT JOIN park p ON r.record_type = 'park' AND p.id = r.record_id
         WHERE r.state = 'pending' AND r.erased_at IS NULL AND ($1::uuid IS NULL OR r.id > $1)
         ORDER BY r.id
         LIMIT $2"#,
                after as _,
                limit + 1,
            )
            .fetch_all(&db)
            .await?
        }
        ReviewList::Accepted => {
            // Pages by when they were Accepted, then by ID, from the cursor's, which may have been Rejected since
            if let Some(after) = after {
                let accepted = sqlx::query_scalar!(
                    r#"SELECT accepted_at IS NOT NULL AS "accepted!" FROM revision WHERE id = $1"#,
                    after as _,
                )
                .fetch_optional(&db)
                .await?;
                if accepted != Some(true) {
                    return Err(ApiError::BadRequest(format!("\"{after}\" is not a cursor")));
                }
            }
            sqlx::query_as!(
                ReviewRow,
                r#"SELECT r.id AS "id: RevisionId", r.record_type AS "record_type: RecordType", r.record_id,
             coalesce(p.name, r.changes -> 'name' ->> 'to') AS record_name,
             to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!",
             to_char(r.accepted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS accepted_at,
             r.state, r.schema_version, r.changes AS "changes: JsonColumn<ParkChanges>", r.superseded_fields,
             NOT EXISTS (
                 SELECT FROM revision earlier
                 WHERE earlier.record_type = r.record_type AND earlier.record_id = r.record_id AND earlier.id < r.id
             ) AS "creation!",
             to_char(r.rejected_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS rejected_at,
             CASE WHEN r.erased_at IS NULL THEN r.rejected_reason ELSE (
                 SELECT creation.rejected_reason FROM revision creation
                 WHERE creation.record_type = r.record_type AND creation.record_id = r.record_id
                 ORDER BY creation.id LIMIT 1
             ) END AS rejected_reason,
             rejecter.username AS "rejected_by?", r.kept_fields,
             to_char(r.erased_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS erased_at,
             c.username, c.review_passed_at IS NULL AS "in_review!",
             c.auth_user_id IS NOT NULL AS "has_account!",
             (SELECT count(*) FROM revision mine
              WHERE mine.contributor_id = r.contributor_id AND mine.state = 'accepted') AS "accepted!",
             (SELECT count(*) FROM revision mine
              WHERE mine.contributor_id = r.contributor_id AND mine.state = 'rejected'
                  AND NOT (mine.accepted_at IS NULL AND mine.rejected_by = mine.contributor_id)) AS "rejected!"
         FROM revision r
         JOIN contributor c ON c.id = r.contributor_id
         LEFT JOIN contributor rejecter ON rejecter.id = r.rejected_by
         LEFT JOIN park p ON r.record_type = 'park' AND p.id = r.record_id
         WHERE r.state = 'accepted' AND r.erased_at IS NULL
             AND ($1::uuid IS NULL
                 OR (r.accepted_at, r.id) < (SELECT cursor.accepted_at, cursor.id FROM revision cursor WHERE cursor.id = $1))
         ORDER BY r.accepted_at DESC, r.id DESC
         LIMIT $2"#,
                after as _,
                limit + 1,
            )
            .fetch_all(&db)
            .await?
        }
        ReviewList::Rejected => {
            // Pages by when they were Rejected, then by ID, from the cursor's. Withdrawals are left out, as
            // ContributorStanding's counts leave them
            if let Some(after) = after {
                let listed = sqlx::query_scalar!(
                    r#"SELECT state = 'rejected' AND NOT (accepted_at IS NULL AND rejected_by = contributor_id) AS "listed!"
                     FROM revision WHERE id = $1"#,
                    after as _,
                )
                .fetch_optional(&db)
                .await?;
                if listed != Some(true) {
                    return Err(ApiError::BadRequest(format!("\"{after}\" is not a cursor")));
                }
            }
            sqlx::query_as!(
                ReviewRow,
                r#"SELECT r.id AS "id: RevisionId", r.record_type AS "record_type: RecordType", r.record_id,
             coalesce(p.name, r.changes -> 'name' ->> 'to') AS record_name,
             to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!",
             to_char(r.accepted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS accepted_at,
             r.state, r.schema_version, r.changes AS "changes: JsonColumn<ParkChanges>", r.superseded_fields,
             NOT EXISTS (
                 SELECT FROM revision earlier
                 WHERE earlier.record_type = r.record_type AND earlier.record_id = r.record_id AND earlier.id < r.id
             ) AS "creation!",
             to_char(r.rejected_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS rejected_at,
             CASE WHEN r.erased_at IS NULL THEN r.rejected_reason ELSE (
                 SELECT creation.rejected_reason FROM revision creation
                 WHERE creation.record_type = r.record_type AND creation.record_id = r.record_id
                 ORDER BY creation.id LIMIT 1
             ) END AS rejected_reason,
             rejecter.username AS "rejected_by?", r.kept_fields,
             to_char(r.erased_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS erased_at,
             c.username, c.review_passed_at IS NULL AS "in_review!",
             c.auth_user_id IS NOT NULL AS "has_account!",
             (SELECT count(*) FROM revision mine
              WHERE mine.contributor_id = r.contributor_id AND mine.state = 'accepted') AS "accepted!",
             (SELECT count(*) FROM revision mine
              WHERE mine.contributor_id = r.contributor_id AND mine.state = 'rejected'
                  AND NOT (mine.accepted_at IS NULL AND mine.rejected_by = mine.contributor_id)) AS "rejected!"
         FROM revision r
         JOIN contributor c ON c.id = r.contributor_id
         LEFT JOIN contributor rejecter ON rejecter.id = r.rejected_by
         LEFT JOIN park p ON r.record_type = 'park' AND p.id = r.record_id
         WHERE r.state = 'rejected' AND NOT (r.accepted_at IS NULL AND r.rejected_by = r.contributor_id)
             AND ($1::uuid IS NULL
                 OR (r.rejected_at, r.id) < (SELECT cursor.rejected_at, cursor.id FROM revision cursor WHERE cursor.id = $1))
         ORDER BY r.rejected_at DESC, r.id DESC
         LIMIT $2"#,
                after as _,
                limit + 1,
            )
            .fetch_all(&db)
            .await?
        }
    };
    let next = if rows.len() as i64 > limit {
        rows.truncate(limit as usize);
        rows.last().map(|revision| revision.id.to_string())
    } else {
        None
    };

    let ids: Vec<ParkId> = rows.iter().map(|row| ParkId::from(row.record_id)).collect();
    let mut db = db.acquire().await?;
    let current: HashMap<ParkId, Park> = parks::load_parks(&mut db, &ids).await?;
    let mut revisions = Vec::with_capacity(rows.len());
    for row in rows {
        revision::check_schema(row.id, row.schema_version)?;
        let id = ParkId::from(row.record_id);
        // A record with several Revisions listed is read once, and given to each
        let park = current.get(&id).cloned();
        let changes = row.changes.0;
        let (superseded_fields, kept_fields) = match (&park, list) {
            (Some(park), ReviewList::Pending) => (
                parks::superseded_fields(&mut db, row.id, id, park, &changes).await?,
                Vec::new(),
            ),
            (Some(park), ReviewList::Accepted) if !row.creation => {
                let (_, kept) =
                    parks::undo_changes(&mut db, row.id, park, &changes, &row.superseded_fields)
                        .await?;
                (row.superseded_fields, kept)
            }
            // As stored when Rejected
            (_, ReviewList::Rejected) => (row.superseded_fields, row.kept_fields),
            _ => (row.superseded_fields, Vec::new()),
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
                has_account: row.has_account,
            },
            created_at: row.created_at,
            accepted_at: row.accepted_at,
            state: row.state.parse().map_err(ApiError::Internal)?,
            changes,
            current: park,
            superseded_fields,
            kept_fields,
            rejected_at: row.rejected_at,
            rejected_reason: row.rejected_reason,
            rejected_by: row.rejected_by,
            erased_at: row.erased_at,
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
/// Rejects a Revision, with an optional public `reason`. A Pending one is never applied: it changes no record and writes
/// no Change Feed entry. An Accepted one has the fields it applied set back to their values before it, except any
/// changed since, listed in `kept_fields`; Status History, Name History and Areas each count as one field. An Accepted
/// creation removes its record, whose ID then answers `410`; its later Revisions stay. No Revision is written, and a
/// Change Feed entry is when anything was set back or removed. For Trusted Contributors and above, but only Moderators
/// and Admins for an Accepted creation; or a Pending Revision's own Contributor, Withdrawing it, whatever their role. See
/// ADR 0011, ADR 0012 and ADR 0013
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
        (status = 409, description = "It's been Rejected already, or its record has been removed", body = ErrorBody),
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
    // Held until the Reject ends, so a concurrent Accept or Reject waits, then finds it Accepted or Rejected. The first
    // Revision of a record is its creation
    let found = sqlx::query!(
        r#"SELECT r.record_id, r.contributor_id AS "contributor_id: ContributorId", r.state, r.schema_version,
             r.changes AS "changes: JsonColumn<ParkChanges>", r.superseded_fields,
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
    let state: RevisionState = found.state.parse().map_err(ApiError::Internal)?;
    // Its own Contributor may Withdraw it while Pending, whatever their role. Only Trusted Contributors and above Reject
    // Accepted ones, their own too
    if found.contributor_id != contributor || state == RevisionState::Accepted {
        role.at_least(Role::TrustedContributor)?;
    }
    let kept_fields = match state {
        RevisionState::Pending => Vec::new(),
        RevisionState::Rejected => {
            return Err(ApiError::Conflict(
                None,
                "This Revision has been Rejected already.".to_owned(),
            ));
        }
        RevisionState::Accepted if found.creation => {
            // Removing a record is for Moderators and Admins only. See GLOSSARY.md
            role.at_least(Role::Moderator)?;
            parks::remove_park(&mut tx, ParkId::from(found.record_id)).await?;
            Vec::new()
        }
        RevisionState::Accepted => {
            revision::check_schema(id, found.schema_version)?;
            parks::reject_changes(
                &mut tx,
                id,
                ParkId::from(found.record_id),
                &found.changes.0,
                &found.superseded_fields,
            )
            .await?
        }
    };
    mark_rejected(&mut tx, id, contributor, reason.as_deref(), &kept_fields).await?;
    tx.commit().await?;
    Ok(Json(RejectedRevision {
        id,
        state: RevisionState::Rejected,
        kept_fields,
    }))
}

/// Marks the Revision `id` Rejected by `contributor`, with `reason` and the fields it left as they were, `kept_fields`,
/// once whatever Rejecting it changes is done. Shared with an Admin Delete (`crate::admin`). See ADR 0012
pub(crate) async fn mark_rejected(
    tx: &mut sqlx::PgConnection,
    id: RevisionId,
    contributor: ContributorId,
    reason: Option<&str>,
    kept_fields: &[String],
) -> Result<(), sqlx::Error> {
    // The clock, not the transaction's start, so it's when the Park's row was held. See parks::fields_changed_since
    sqlx::query!(
        "UPDATE revision SET rejected_by = $2, rejected_at = clock_timestamp(), rejected_reason = $3, kept_fields = $4
         WHERE id = $1",
        id as _,
        contributor as _,
        reason,
        kept_fields,
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Passes `contributor` through review if they're in it and their Revisions Accepted and not later Rejected, less
/// those Rejected except by Withdrawing, now reach `threshold`. See ADR 0013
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
                      - count(*) FILTER (WHERE state = 'rejected'
                          AND NOT (accepted_at IS NULL AND rejected_by = contributor_id))
                  FROM revision WHERE contributor_id = $1) >= $2",
        contributor as _,
        threshold,
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}
