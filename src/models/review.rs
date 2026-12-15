//! Review: Accepting, Rejecting, Withdrawing and Deleting Revisions. Every time it records comes from the app's clock
//! (`laravel::now()`), as saves' do, never the database's, so the two can never disagree on their order.

use std::collections::HashMap;

use laravel::db::{self, Json};
use laravel::str::Uuid;
use laravel::validation::invalid;

use super::park::{read_names, read_statuses, record_change};
use super::revision::{AreasChange, FieldChange};
use super::{Area, Park, ParkChanges, RecordType, Revision, RevisionState, Role, User};

pub const MAX_REASON_LENGTH: usize = 500;

pub struct ReviewConfig {
    pub threshold: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReviewAction {
    Accept,
    Reject,
    Withdraw,
}

impl Role {
    pub fn can_review(self) -> bool {
        self != Self::Contributor
    }

    pub fn can_accept(self) -> bool {
        matches!(self, Self::Moderator | Self::Admin)
    }
}

impl User {
    pub fn is_contributor(&self) -> bool {
        self.email.is_some() && self.has_completed_onboarding()
    }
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
        let park = lock_record(first.record_id).await?;
        let revision = Revision::find(id).await?.ok_or_else(|| laravel::abort(404))?;
        let own = revision.contributor_id == actor_id;
        let creation = is_creation(&revision);
        let pending = revision.state == RevisionState::Pending;
        match action {
            ReviewAction::Accept => laravel::abort_unless(actor.role.can_accept() && !own, 403)?,
            ReviewAction::Reject => laravel::abort_unless(actor.role.can_review(), 403)?,
            ReviewAction::Withdraw => laravel::abort_unless(own, 403)?,
        }
        if actor.needs_terms() {
            invalid!(terms_outdated => "Accept the current contributor terms before reviewing Revisions.");
        }
        laravel::abort_unless(revision.erased_at.is_none() && revision.state != RevisionState::Rejected, 409)?;
        match action {
            ReviewAction::Accept => {
                laravel::abort_unless(pending, 409)?;
                laravel::abort_unless(creation == park.is_none(), 409)?;
                let skipped = apply_revision(&revision, park, false, true).await?;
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
                                        count(*) FILTER (WHERE state = 'rejected'
                                            AND NOT rejected_with_record
                                            AND (accepted_at IS NOT NULL OR rejected_by <> contributor_id))
                                 FROM revisions WHERE contributor_id = {author}) >= {threshold}")
                    .statement()
                    .await?;
            }
            ReviewAction::Reject | ReviewAction::Withdraw => {
                laravel::abort_unless(action != ReviewAction::Withdraw || pending, 409)?;
                let kept = if pending {
                    Vec::new()
                } else if creation {
                    laravel::abort_unless(actor.role.can_accept(), 403)?;
                    laravel::abort_unless(park.is_some(), 409)?;
                    remove_park(revision.record_id, actor_id).await?;
                    Vec::new()
                } else {
                    laravel::abort_unless(park.is_some(), 409)?;
                    apply_revision(&revision, park, true, true).await?
                };
                mark_rejected(id, actor_id, reason, kept).await?;
            }
        }
        Ok(())
    }).await
}

fn review_threshold() -> laravel::Result<i64> {
    laravel::config()
        .section::<ReviewConfig>()
        .threshold
        .parse()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| laravel::Error::msg("REVIEW_THRESHOLD must be a whole number of at least 1"))
}

async fn lock_record(id: Uuid) -> laravel::Result<Option<Park>> {
    let key = format!("padb:park:{id}");
    // See ADR 0024.
    db::query!("SELECT pg_advisory_xact_lock(hashtextextended({key}, 0))")
        .statement()
        .await?;
    Park::query()
        .filter(Park::id.eq(id))
        .lock_for_update()
        .first()
        .await
}

pub fn is_creation(revision: &Revision) -> bool {
    revision
        .changes
        .0
        .name
        .as_ref()
        .is_some_and(|name| name.from.is_none() && name.to.is_some())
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

async fn remove_park(id: Uuid, actor: i64) -> laravel::Result<()> {
    Park::query().filter(Park::id.eq(id)).delete().await?;
    Revision::query()
        .filter(Revision::record_type.eq(RecordType::Park))
        .filter(Revision::record_id.eq(id))
        .filter(Revision::state.eq(RevisionState::Pending))
        .update()
        .rejected_by(actor)
        .rejected_at(laravel::now())
        .rejected_with_record(true)
        .await?;
    record_change(id).await
}

pub async fn delete_park(id: Uuid, username: &str, reason: Option<String>) -> laravel::Result<()> {
    db::transaction(async move |_| {
        let username = username.to_lowercase();
        // See ADR 0024.
        let actor_id = db::query!("SELECT id FROM users WHERE lower(username) = {username}")
            .scalar::<i64>().await?.ok_or_else(|| laravel::Error::msg("No such Contributor"))?;
        let actor = User::query().filter(User::id.eq(actor_id)).lock_for_update().first().await?
            .filter(|user| user.is_contributor() && user.role == Role::Admin)
            .ok_or_else(|| laravel::Error::msg("Only an Admin can Delete a Park"))?;
        if actor.banned_at.is_some() {
            return Err(laravel::Error::msg(format!("{username} is banned")));
        }
        let park = lock_record(id).await?;
        let creation = Revision::query()
            .filter(Revision::record_id.eq(id)).order_by(Revision::id).first().await?
            .ok_or_else(|| laravel::Error::msg("No such Park"))?;
        if creation.erased_at.is_some() {
            return Ok(());
        }
        if park.is_some() {
            remove_park(id, actor.id).await?;
        }
        if creation.state != RevisionState::Rejected {
            mark_rejected(creation.id, actor.id, None, Vec::new()).await?;
        }
        let creation_id = creation.id;
        let now = laravel::now();
        // See ADR 0024.
        db::query!("UPDATE revisions SET changes = jsonb_build_object(), erased_by = {actor_id}, erased_at = {now},
                    rejected_reason = CASE WHEN id = {creation_id} THEN {reason} END
                    WHERE record_type = 'park' AND record_id = {id}")
            .statement().await?;
        Ok(())
    }).await
}

pub async fn fields_changed_since(revision: &Revision) -> laravel::Result<Vec<String>> {
    #[derive(db::FromRow)]
    struct Changed {
        field: String,
    }
    let record = revision.record_id;
    let id = revision.id;
    // See ADR 0024.
    let fields: Vec<Changed> = db::query!("SELECT DISTINCT field
                FROM revisions made, revisions later, jsonb_object_keys(later.changes) AS field
                WHERE made.id = {id} AND later.record_type = 'park' AND later.record_id = {record}
                    AND later.id <> made.id AND later.accepted_at IS NOT NULL
                    AND NOT jsonb_exists(later.superseded_fields, field)
                    AND ((later.accepted_by IS NULL AND later.id > made.id)
                        OR (later.accepted_by IS NOT NULL AND later.accepted_at >= made.created_at)
                        OR (later.rejected_at >= made.created_at AND NOT jsonb_exists(later.kept_fields, field)))")
        .select_as().await?;
    Ok(fields.into_iter().map(|row| row.field).collect())
}

pub async fn preview_skipped(
    revision: &Revision,
    park: Option<Park>,
) -> laravel::Result<Vec<String>> {
    apply_revision(
        revision,
        park,
        revision.state == RevisionState::Accepted,
        false,
    )
    .await
}

fn field_value(
    change: &FieldChange<String>,
    current: Option<&String>,
    undo: bool,
) -> Option<String> {
    let (from, to) = if undo {
        (&change.to, &change.from)
    } else {
        (&change.from, &change.to)
    };
    (from.as_ref() == current).then(|| to.clone()).flatten()
}

fn area_change(change: &AreasChange, current: &[Area], undo: bool) -> Option<AreasChange> {
    let mut next = change.clone();
    if undo {
        std::mem::swap(&mut next.added, &mut next.removed);
        for area in &mut next.changed {
            std::mem::swap(&mut area.name.from, &mut area.name.to);
        }
    }
    let by_id: HashMap<_, _> = current.iter().map(|area| (area.id, &area.name)).collect();
    (next.added.iter().all(|area| !by_id.contains_key(&area.id))
        && next
            .removed
            .iter()
            .all(|area| by_id.get(&area.id) == Some(&&area.name))
        && next
            .changed
            .iter()
            .all(|area| by_id.get(&area.id).copied() == area.name.from.as_ref()))
    .then_some(next)
}

// See ADR 0012 and ADR 0018.
async fn apply_revision(
    revision: &Revision,
    park: Option<Park>,
    undo: bool,
    write: bool,
) -> laravel::Result<Vec<String>> {
    laravel::abort_unless(revision.schema_version == ParkChanges::SCHEMA_VERSION, 409)?;
    let id = revision.record_id;
    let changes = &revision.changes.0;
    let since = fields_changed_since(revision).await?;
    let superseded = &revision.superseded_fields.0;
    let eligible = |field: &str| {
        !since.iter().any(|changed| changed == field)
            && !(undo && superseded.iter().any(|skipped| skipped == field))
    };
    let mut name = changes
        .name
        .as_ref()
        .filter(|_| eligible("name"))
        .and_then(|change| field_value(change, park.as_ref().map(|park| &park.name), undo));
    let country = changes
        .country
        .as_ref()
        .filter(|_| eligible("country"))
        .and_then(|change| field_value(change, park.as_ref().map(|park| &park.country), undo));
    let mut names = if let Some(change) = changes
        .name_history
        .as_ref()
        .filter(|_| eligible("name_history"))
    {
        let current = read_names(id).await?;
        if undo {
            change.reverted_from(&current)
        } else {
            change.applied_to(&current)
        }
    } else {
        None
    };
    let statuses = if let Some(change) = changes
        .status_history
        .as_ref()
        .filter(|_| eligible("status_history"))
    {
        let current = read_statuses(id).await?;
        if undo {
            change.reverted_from(&current)
        } else {
            change.applied_to(&current)
        }
    } else {
        None
    };
    let areas = if let Some(change) = changes.areas.as_ref().filter(|_| eligible("areas")) {
        let current = Area::query().filter(Area::park_id.eq(id)).get().await?;
        area_change(change, &current, undo)
    } else {
        None
    };
    if (changes.name.is_some() && name.is_none())
        || (changes.name_history.is_some() && names.is_none())
    {
        name = None;
        names = None;
    }
    let skipped = [
        ("name", changes.name.is_some(), name.is_some()),
        ("country", changes.country.is_some(), country.is_some()),
        (
            "status_history",
            changes.status_history.is_some(),
            statuses.is_some(),
        ),
        (
            "name_history",
            changes.name_history.is_some(),
            names.is_some(),
        ),
        ("areas", changes.areas.is_some(), areas.is_some()),
    ]
    .into_iter()
    .filter(|(field, changed, applied)| {
        *changed && !applied && !(undo && superseded.iter().any(|skipped| skipped == field))
    })
    .map(|(field, _, _)| field.to_owned())
    .collect();
    if write
        && (name.is_some()
            || country.is_some()
            || names.is_some()
            || statuses.is_some()
            || areas.is_some())
    {
        let name = name
            .or_else(|| park.as_ref().map(|park| park.name.clone()))
            .ok_or_else(|| laravel::Error::msg("A Park needs a name"))?;
        let country = country
            .or_else(|| park.as_ref().map(|park| park.country.clone()))
            .ok_or_else(|| laravel::Error::msg("A Park needs a country"))?;
        Park::write_revision(id, park, name, country, names, statuses, areas).await?;
    }
    Ok(skipped)
}
