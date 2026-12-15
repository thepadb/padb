use std::collections::{HashMap, HashSet};

use laravel::auth::Auth;
use laravel::db;
use laravel::head::{self, Head};
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::str::Uuid;
use laravel::validation::invalid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::accounts::sign_in_page;
use crate::http::resources::ParkResource;
use crate::models::review::{
    MAX_REASON_LENGTH, ReviewAction, fields_changed_since, is_creation, preview_skipped,
    review_revision,
};
use crate::models::{Park, ParkDetails, Revision, RevisionState, User};

#[derive(Clone, Copy, Deserialize, Serialize, Enum, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReviewTab {
    Pending,
    Recent,
    Rejected,
}

#[laravel::query]
pub struct ReviewQuery {
    pub tab: Option<String>,
    pub after: Option<String>,
}

#[derive(Deserialize)]
pub struct RevisionPath {
    pub revision: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Reason {
    reason: Option<String>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
pub struct ReviewProps {
    tab: ReviewTab,
    revisions: Vec<ReviewItem>,
    next: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct ReviewItem {
    id: String,
    record_id: String,
    record_name: Option<String>,
    changes: Value,
    current: Option<ParkResource>,
    created_at: String,
    accepted_at: Option<String>,
    rejected_at: Option<String>,
    rejected_reason: Option<String>,
    rejected_by: Option<String>,
    superseded_fields: Vec<String>,
    kept_fields: Vec<String>,
    skipped_now: Vec<String>,
    erased: bool,
    creation: bool,
    author: String,
    author_in_review: bool,
    accepted: i64,
    rejected: i64,
    can_accept: bool,
    can_reject: bool,
    can_withdraw: bool,
    can_promote: bool,
    can_demote: bool,
}

#[derive(db::FromRow)]
struct ReviewRow {
    id: Uuid,
    erased: bool,
    author: String,
    author_in_review: bool,
    author_has_account: bool,
    accepted: i64,
    rejected: i64,
    reason: Option<String>,
    rejected_by: Option<String>,
}

const PAGE_SIZE: i64 = 20;

pub async fn show(auth: Auth<User>, Query(query): Query<ReviewQuery>) -> laravel::Result<Response> {
    let Some(viewer) = auth.user().await? else {
        return Ok(Redirect::to(laravel::url::route(
            sign_in_page,
            [("redirect", "/review")],
        )?)
        .into_response());
    };
    laravel::abort_unless(viewer.is_contributor() && viewer.role.can_review(), 403)?;
    let tab = match query.tab.as_deref() {
        None | Some("pending") => ReviewTab::Pending,
        Some("recent") => ReviewTab::Recent,
        Some("rejected") => ReviewTab::Rejected,
        Some(_) => return Err(laravel::abort(400)),
    };
    let state = match tab {
        ReviewTab::Pending => RevisionState::Pending,
        ReviewTab::Recent => RevisionState::Accepted,
        ReviewTab::Rejected => RevisionState::Rejected,
    };
    let after = query
        .after
        .as_deref()
        .map(Uuid::parse_str)
        .transpose()
        .map_err(|_| laravel::abort(400))?;
    if let Some(after) = after {
        let cursor = Revision::find(after)
            .await?
            .ok_or_else(|| laravel::abort(400))?;
        let valid = match tab {
            ReviewTab::Pending => true,
            ReviewTab::Recent => cursor.accepted_at.is_some(),
            ReviewTab::Rejected => {
                cursor.state == RevisionState::Rejected
                    && ((!cursor.rejected_with_record
                        && (cursor.accepted_at.is_some()
                            || cursor.rejected_by != Some(cursor.contributor_id)))
                        || (cursor.erased_at.is_some()
                            && is_first_revision(cursor.record_id, cursor.id).await?))
            }
        };
        laravel::abort_unless(valid, 400)?;
    }
    let limit = PAGE_SIZE + 1;
    // See ADR 0024.
    let mut rows: Vec<ReviewRow> = db::query!(
        "SELECT r.id, r.erased_at IS NOT NULL AS erased,
                author.username AS author, author.review_passed_at IS NULL AS author_in_review,
                author.email IS NOT NULL AND author.terms_accepted_at IS NOT NULL AS author_has_account,
                rejector.username AS rejected_by,
                CASE WHEN r.erased_at IS NULL THEN r.rejected_reason ELSE (
                    SELECT creation.rejected_reason FROM revisions creation
                    WHERE creation.record_id = r.record_id ORDER BY creation.id LIMIT 1
                ) END AS reason,
                (SELECT count(*) FROM revisions mine WHERE mine.contributor_id = author.id
                    AND mine.state = 'accepted') AS accepted,
                (SELECT count(*) FROM revisions mine WHERE mine.contributor_id = author.id
                    AND mine.state = 'rejected' AND NOT mine.rejected_with_record
                    AND (mine.accepted_at IS NOT NULL OR mine.rejected_by <> mine.contributor_id)) AS rejected
         FROM revisions r JOIN users author ON author.id = r.contributor_id
         LEFT JOIN users rejector ON rejector.id = r.rejected_by
         WHERE r.state = {state} AND (r.erased_at IS NULL OR {state} = 'rejected')
           AND ({state} <> 'rejected'
                OR (NOT r.rejected_with_record AND (r.accepted_at IS NOT NULL OR r.rejected_by <> r.contributor_id))
                OR (r.erased_at IS NOT NULL AND NOT EXISTS (
                    SELECT FROM revisions earlier WHERE earlier.record_id = r.record_id AND earlier.id < r.id
                )))
           AND ({after}::uuid IS NULL
                OR ({state} = 'pending' AND r.id > {after})
                OR ({state} = 'accepted' AND (r.accepted_at, r.id) <
                    (SELECT accepted_at, id FROM revisions WHERE id = {after}))
                OR ({state} = 'rejected' AND (r.rejected_at, r.id) <
                    (SELECT rejected_at, id FROM revisions WHERE id = {after})))
         ORDER BY CASE WHEN {state} = 'pending' THEN r.id END ASC,
                  CASE WHEN {state} = 'accepted' THEN r.accepted_at ELSE r.rejected_at END DESC,
                  r.id DESC LIMIT {limit}"
    ).select_as().await?;
    let has_more = rows.len() > PAGE_SIZE as usize;
    rows.truncate(PAGE_SIZE as usize);
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|row| row.id.to_string());
    let mut batch: HashMap<_, _> = Revision::query()
        .find_many(rows.iter().map(|row| row.id))
        .await?
        .into_iter()
        .filter(|revision| revision.state == state)
        .map(|revision| (revision.id, revision))
        .collect();
    let parks: HashMap<_, _> = Park::query()
        .find_many(
            batch
                .values()
                .filter(|revision| revision.erased_at.is_none())
                .map(|revision| revision.record_id)
                .collect::<HashSet<_>>(),
        )
        .await?
        .into_iter()
        .map(|park| (park.id, park))
        .collect();
    let details = ParkDetails::load(parks.keys().copied().collect()).await?;
    let changed = fields_changed_since(
        batch
            .values()
            .filter(|revision| {
                revision.erased_at.is_none()
                    && previews(
                        tab,
                        is_creation(revision),
                        parks.contains_key(&revision.record_id),
                    )
            })
            .map(|revision| revision.id)
            .collect(),
    )
    .await?;
    let empty_details = ParkDetails::default();
    let mut revisions = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(revision) = batch.remove(&row.id) else {
            continue;
        };
        let erased = revision.erased_at.is_some();
        if erased != row.erased {
            continue;
        }
        let park = parks.get(&revision.record_id);
        let details = details.get(&revision.record_id).unwrap_or(&empty_details);
        let creation = is_creation(&revision);
        let pending = tab == ReviewTab::Pending;
        let can_withdraw = pending && revision.contributor_id == viewer.id;
        let can_accept = pending
            && viewer.role.can_accept()
            && revision.contributor_id != viewer.id
            && (creation || park.is_some());
        let can_reject = (pending && !can_withdraw)
            || (tab == ReviewTab::Recent
                && park.is_some()
                && (!creation || viewer.role.can_accept()));
        // See ADR 0013.
        let moderates =
            viewer.may_moderate() && revision.contributor_id != viewer.id && row.author_has_account;
        let can_promote = moderates && pending && row.author_in_review;
        let can_demote = moderates && tab == ReviewTab::Recent && !row.author_in_review;
        let skipped_now = if !erased && previews(tab, creation, park.is_some()) {
            let since = changed.get(&revision.id).map_or(&[][..], Vec::as_slice);
            preview_skipped(&revision, park, details, since)?
        } else {
            Vec::new()
        };
        let record_name = (!erased)
            .then(|| {
                park.as_ref().map(|park| park.name.clone()).or_else(|| {
                    revision
                        .changes
                        .0
                        .name
                        .as_ref()
                        .and_then(|name| name.to.clone())
                })
            })
            .flatten();
        let current = if erased {
            None
        } else {
            park.map(|park| ParkResource::from_park(park, details))
        };
        revisions.push(ReviewItem {
            id: revision.id.to_string(),
            record_id: revision.record_id.to_string(),
            record_name,
            changes: serde_json::to_value(revision.changes.0)?,
            current,
            created_at: revision.created_at.to_string(),
            accepted_at: revision.accepted_at.map(|when| when.to_string()),
            rejected_at: revision.rejected_at.map(|when| when.to_string()),
            rejected_reason: row.reason,
            rejected_by: row.rejected_by,
            superseded_fields: revision.superseded_fields.0,
            kept_fields: revision.kept_fields.0,
            skipped_now,
            erased,
            creation,
            author: row.author,
            author_in_review: row.author_in_review,
            accepted: row.accepted,
            rejected: row.rejected,
            can_accept,
            can_reject,
            can_withdraw,
            can_promote,
            can_demote,
        });
    }
    head::merge(Head::new().title("Review"));
    Ok(typegen::render(ReviewProps {
        tab,
        revisions,
        next,
    })
    .into_response())
}

fn previews(tab: ReviewTab, creation: bool, current: bool) -> bool {
    tab == ReviewTab::Pending || (tab == ReviewTab::Recent && !creation && current)
}

async fn is_first_revision(record: Uuid, revision: Uuid) -> laravel::Result<bool> {
    Ok(!Revision::query()
        .filter(Revision::record_id.eq(record))
        .filter(Revision::id.lt(revision))
        .exists()
        .await?)
}

pub async fn accept(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<RevisionPath>,
) -> laravel::Result<Redirect> {
    review_revision(revision_id(path)?, user.id, ReviewAction::Accept, None).await?;
    Ok(Redirect::to("/review"))
}

pub async fn reject(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<RevisionPath>,
    Valid(form): Valid<Reason>,
) -> laravel::Result<Redirect> {
    let reason = form
        .reason
        .map(|reason| reason.trim().to_owned())
        .filter(|reason| !reason.is_empty());
    if reason
        .as_ref()
        .is_some_and(|reason| reason.chars().count() > MAX_REASON_LENGTH)
    {
        invalid!(reason => format!("Use at most {MAX_REASON_LENGTH} characters."));
    }
    let id = revision_id(path)?;
    let recent = Revision::find(id)
        .await?
        .is_some_and(|revision| revision.accepted_at.is_some());
    review_revision(id, user.id, ReviewAction::Reject, reason).await?;
    Ok(Redirect::to(if recent {
        "/review?tab=recent"
    } else {
        "/review"
    }))
}

pub async fn withdraw(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<RevisionPath>,
) -> laravel::Result<Redirect> {
    review_revision(revision_id(path)?, user.id, ReviewAction::Withdraw, None).await?;
    Ok(Redirect::to("/settings#your-revisions"))
}

pub async fn withdraw_from_review(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<RevisionPath>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.role.can_review(), 403)?;
    review_revision(revision_id(path)?, user.id, ReviewAction::Withdraw, None).await?;
    Ok(Redirect::to("/review"))
}

fn revision_id(path: RevisionPath) -> laravel::Result<Uuid> {
    Uuid::parse_str(&path.revision).map_err(|_| laravel::abort(404))
}
