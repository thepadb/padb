//! Review: Accepting, Rejecting, Withdrawing and Deleting Revisions. Every time it records comes from the app's clock
//! (`laravel::now()`), as saves' do, never the database's, so the two can never disagree on their order.

use std::collections::HashMap;

use laravel::db::{self, Json};
use laravel::str::Uuid;
use laravel::validation::invalid;

use super::revision::{Direction, LockedRecord};
use super::{RecordType, Revision, RevisionState, Role, User};

pub const MAX_REASON_LENGTH: usize = 500;

pub struct ReviewConfig {
    pub threshold: Option<i64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReviewAction {
    Accept,
    Reject,
    Withdraw,
}

pub async fn review_revision(
    id: Uuid,
    actor_id: i64,
    action: ReviewAction,
    reason: Option<String>,
) -> laravel::Result<()> {
    db::transaction(async move |_| {
        let first = Revision::find(id).await?.ok_or_else(|| laravel::abort(404))?;
        let author_id = first.contributor_id;
        // See ADR 0024.
        db::query!("SELECT id FROM users WHERE id IN ({actor_id}, {author_id}) ORDER BY id FOR NO KEY UPDATE")
            .select()
            .await?;
        let actor = User::find(actor_id).await?
            .filter(|user| user.is_contributor() && user.banned_at.is_none())
            .ok_or_else(|| laravel::abort(403))?;
        let record = first.record_type.lock(first.record_id).await?;
        let revision = Revision::find(id).await?.ok_or_else(|| laravel::abort(404))?;
        let own = revision.contributor_id == actor_id;
        let pending = revision.state == RevisionState::Pending;
        match action {
            ReviewAction::Accept => laravel::abort_unless(actor.can_accept() && !own, 403)?,
            ReviewAction::Reject => laravel::abort_unless(actor.can_review(), 403)?,
            ReviewAction::Withdraw => laravel::abort_unless(own, 403)?,
        }
        if actor.needs_terms() {
            invalid!(terms_outdated => "Accept the current contributor terms before reviewing Revisions.");
        }
        laravel::abort_unless(revision.erased_at.is_none() && revision.state != RevisionState::Rejected, 409)?;
        // See ADR 0012.
        let creation = revision.describe()?.creation;
        match action {
            ReviewAction::Accept => {
                laravel::abort_unless(pending, 409)?;
                laravel::abort_unless(creation != record.exists(), 409)?;
                let skipped = apply_revision(&revision, record, Direction::Apply).await?;
                let now = laravel::now();
                Revision::query()
                    .filter(Revision::id.eq(id))
                    .update()
                    .accepted_by(actor_id)
                    .accepted_at(now)
                    .superseded_fields(Json(skipped))
                    .await?;
                let author = revision.contributor_id;
                let threshold = review_threshold()?;
                let now = laravel::now();
                // See ADR 0024.
                db::query!("UPDATE users SET review_passed_at = {now}
                            WHERE id = {author} AND review_passed_at IS NULL
                            AND (SELECT count(*) FILTER (WHERE state = 'accepted') -
                                        count(*) FILTER (WHERE counts_as_rejection)
                                 FROM revisions WHERE contributor_id = {author}) >= {threshold}")
                    .statement()
                    .await?;
            }
            ReviewAction::Reject | ReviewAction::Withdraw => {
                laravel::abort_unless(action != ReviewAction::Withdraw || pending, 409)?;
                let kept = if pending {
                    Vec::new()
                } else if creation {
                    laravel::abort_unless(actor.can_accept(), 403)?;
                    laravel::abort_unless(record.exists(), 409)?;
                    remove_record(revision.record_type, revision.record_id, actor_id).await?;
                    Vec::new()
                } else {
                    laravel::abort_unless(record.exists(), 409)?;
                    apply_revision(&revision, record, Direction::Undo).await?
                };
                mark_rejected(id, actor_id, reason, kept).await?;
                if !pending && creation {
                    // See ADR 0011.
                    revision.record_type.record_change(revision.record_id).await?;
                }
            }
        }
        Ok(())
    }).await
}

fn review_threshold() -> laravel::Result<i64> {
    laravel::config()
        .section::<ReviewConfig>()
        .threshold
        .ok_or_else(|| laravel::Error::msg("REVIEW_THRESHOLD must be a whole number of at least 1"))
}

async fn apply_revision(
    revision: &Revision,
    record: Box<dyn LockedRecord>,
    direction: Direction,
) -> laravel::Result<Vec<String>> {
    let mut changed = fields_changed_since(vec![revision.id]).await?;
    let since = changed.remove(&revision.id).unwrap_or_default();
    record.apply(revision, &since, direction).await
}

async fn mark_rejected(
    id: Uuid,
    actor: i64,
    reason: Option<String>,
    kept: Vec<String>,
) -> laravel::Result<()> {
    Revision::query()
        .filter(Revision::id.eq(id))
        .update()
        .rejected_by(actor)
        .rejected_at(laravel::now())
        .rejected_reason(reason)
        .kept_fields(Json(kept))
        .await?;
    Ok(())
}

// See ADR 0012.
async fn remove_record(record_type: RecordType, id: Uuid, actor: i64) -> laravel::Result<()> {
    record_type.remove(id).await?;
    Revision::query()
        .filter(Revision::record_type.eq(record_type))
        .filter(Revision::record_id.eq(id))
        .filter(Revision::state.eq(RevisionState::Pending))
        .update()
        .rejected_by(actor)
        .rejected_at(laravel::now())
        .rejected_with_record(true)
        .await?;
    Ok(())
}

// See ADR 0012.
pub async fn delete_record(
    record_type: RecordType,
    id: Uuid,
    username: &str,
    reason: Option<String>,
) -> laravel::Result<()> {
    db::transaction(async move |_| {
        let username = username.to_lowercase();
        // See ADR 0024.
        let actor_id = db::query!("SELECT id FROM users WHERE lower(username) = {username}")
            .scalar::<i64>().await?.ok_or_else(|| laravel::Error::msg("No such Contributor"))?;
        let actor = User::query().filter(User::id.eq(actor_id)).lock_for_update().first().await?
            .filter(|user| user.is_contributor() && user.role == Role::Admin)
            .ok_or_else(|| laravel::Error::msg(format!("Only an Admin can Delete a {}", record_type.label())))?;
        if actor.banned_at.is_some() {
            return Err(laravel::Error::msg(format!("{username} is banned")));
        }
        let record = record_type.lock(id).await?;
        let creation = Revision::query()
            .filter(Revision::record_type.eq(record_type))
            .filter(Revision::record_id.eq(id)).order_by(Revision::id).first().await?
            .ok_or_else(|| laravel::Error::msg(format!("No such {}", record_type.label())))?;
        if creation.erased_at.is_some() {
            return Ok(());
        }
        let was_live = record.exists();
        if was_live {
            remove_record(record_type, id, actor.id).await?;
        }
        if creation.state != RevisionState::Rejected {
            mark_rejected(creation.id, actor.id, None, Vec::new()).await?;
        }
        let creation_id = creation.id;
        let now = laravel::now();
        // See ADR 0024.
        db::query!("UPDATE revisions SET changes = jsonb_build_object(), erased_by = {actor_id}, erased_at = {now},
                    rejected_reason = CASE WHEN id = {creation_id} THEN {reason} END
                    WHERE record_type = {record_type} AND record_id = {id}")
            .statement().await?;
        if was_live || creation.accepted_at.is_some() {
            // See ADR 0011.
            record_type.record_change(id).await?;
        }
        Ok(())
    }).await
}

/// The fields later Revisions have changed, by the ID of the Revision asked about. Each Area is a field of its own,
/// `areas.<id>`.
pub async fn fields_changed_since(ids: Vec<Uuid>) -> laravel::Result<HashMap<Uuid, Vec<String>>> {
    #[derive(db::FromRow)]
    struct Changed {
        id: Uuid,
        field: String,
    }
    let mut changed: HashMap<Uuid, Vec<String>> = HashMap::new();
    if ids.is_empty() {
        return Ok(changed);
    }
    let ids = Json(ids);
    // See ADR 0012 and ADR 0024.
    let fields: Vec<Changed> = db::query!("SELECT DISTINCT made.id, field
                FROM revisions made, revisions later, LATERAL (
                    SELECT jsonb_object_keys(later.changes)
                    UNION ALL
                    SELECT 'areas.' || (area ->> 'id') FROM jsonb_path_query(later.changes, '$.areas.*[*]') AS area
                ) AS changed (field)
                WHERE made.id IN (SELECT value::uuid FROM jsonb_array_elements_text({ids}::jsonb))
                    AND later.record_type = made.record_type AND later.record_id = made.record_id
                    AND later.id <> made.id AND later.accepted_at IS NOT NULL
                    AND NOT jsonb_exists_any(later.superseded_fields, ARRAY[field, split_part(field, '.', 1)])
                    AND ((later.accepted_by IS NULL AND later.id > made.id)
                        OR (later.accepted_by IS NOT NULL AND later.accepted_at >= made.created_at)
                        OR (later.rejected_at >= made.created_at AND NOT jsonb_exists_any(later.kept_fields, ARRAY[field, split_part(field, '.', 1)])))")
        .select_as().await?;
    for row in fields {
        changed.entry(row.id).or_default().push(row.field);
    }
    Ok(changed)
}
