//! Saving, applying, undoing and removing a kind placed at a Park, and reading it for the review pages. A kind
//! implements [`Kind`]; the defaults are those of a kind with no fields of its own. See ADR 0012 and ADR 0024.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::marker::PhantomData;

use laravel::db::{self, Json};
use laravel::model::create;
use laravel::str::Uuid;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::models::User;

use super::super::occurrence_member::{check_not_member, check_owner_change};
use super::super::revision::{
    CurrentRecord, Direction, LockedRecord, RecordQuery, RecordType, Revision, RevisionDescription,
    RevisionRecord,
};
use super::{
    Histories, HistoryEdit, Outcome, Owner, OwnerChange, Placed, PlacedChanges, PlacedPlan,
    PlacedRefusal, Placement,
};

pub(crate) trait KindChanges:
    Serialize + DeserializeOwned + From<PlacedChanges> + Send
{
    const SCHEMA_VERSION: i32 = 1;

    fn placed(&self) -> &PlacedChanges;

    fn is_empty(&self) -> bool {
        self.placed().is_empty()
    }
}

/// A save of one kind. `N` and `C` are the kind's own fields, on creation and on an edit of details.
pub(crate) enum Save<N, C> {
    Create(Placement, N),
    History(HistoryEdit),
    Details {
        owner: Option<OwnerChange>,
        area_id: Option<Option<Uuid>>,
        fields: C,
    },
}

/// The kind's own part of a [`Save`].
pub(crate) enum Fields<N, C> {
    New(N),
    Unchanged,
    Changed(C),
}

pub(crate) enum SaveResult<K, R> {
    Saved(K),
    Pending,
    NotFound,
    Stale,
    Unchanged,
    NotOnboarded,
    Banned,
    TermsOutdated,
    UnsupportedEdit,
    Refused(PlacedRefusal),
    KindRefused(R),
}

/// Why a kind's own checks refuse a save.
pub(crate) enum Refusal<R> {
    Placed(PlacedRefusal),
    Kind(R),
}

impl<K, R> From<Refusal<R>> for SaveResult<K, R> {
    fn from(refusal: Refusal<R>) -> Self {
        match refusal {
            Refusal::Placed(refusal) => Self::Refused(refusal),
            Refusal::Kind(refusal) => Self::KindRefused(refusal),
        }
    }
}

/// The shared fields to write.
pub(crate) struct Core {
    pub id: Uuid,
    pub owner: Owner,
    pub area_id: Option<Uuid>,
    pub name: String,
}

/// Which fields applying or undoing a Revision may still write. See ADR 0012.
pub(crate) struct Eligibility<'a> {
    pub direction: Direction,
    superseded: &'a [String],
    since: &'a [String],
}

impl Eligibility<'_> {
    pub fn was_skipped(&self, field: &str) -> bool {
        self.direction == Direction::Undo && self.superseded.iter().any(|skipped| skipped == field)
    }

    pub fn eligible(&self, field: &str) -> bool {
        !self.was_skipped(field) && !self.since.iter().any(|changed| changed == field)
    }
}

/// What applying or undoing a Revision writes of a kind's own fields.
pub(crate) struct KindPlan<P> {
    pub own: P,
    /// Every field, in the order skipped ones are listed.
    pub outcomes: Vec<Outcome>,
    /// Fields already known to be skipped, listed after the others.
    pub skipped: Vec<String>,
}

pub(crate) trait Kind: Placed + Sized + Send + Sync + 'static {
    const RECORD_TYPE: RecordType;
    const LABEL: &'static str;
    const KEY: &'static str;

    type Changes: KindChanges;
    /// What is read beside the record.
    type Before: AsRef<Histories> + From<Histories> + Default + Send + Sync;
    type New: Send;
    type Change: Send;
    /// The kind's own values to write.
    type Write: Default + Send;
    type Plan: Default + Send;
    type Refusal: Send;

    /// Creates or updates the record's own row and tables.
    fn write(
        record: Option<Self>,
        core: Core,
        write: Self::Write,
    ) -> impl Future<Output = laravel::Result<Self>> + Send;

    /// Each record with what was read beside it, and its view.
    fn current(
        records: Vec<Self>,
    ) -> impl Future<Output = laravel::Result<Vec<(Self, Self::Before, Value)>>> + Send;

    fn load_before(id: Uuid) -> impl Future<Output = laravel::Result<Self::Before>> + Send {
        async move {
            Ok(Self::load_histories(vec![id])
                .await?
                .remove(&id)
                .unwrap_or_default()
                .into())
        }
    }

    /// The kind's own values as a save would leave them.
    fn prepare(
        _record: Option<&Self>,
        _fields: Fields<Self::New, Self::Change>,
    ) -> Result<Self::Write, Self::Refusal> {
        Ok(Self::Write::default())
    }

    /// Checked once the record has a name, before its Park and Area.
    fn validate(
        _write: &mut Self::Write,
        _placement: &Placement,
        _before: &Self::Before,
    ) -> laravel::Result<Result<(), Refusal<Self::Refusal>>> {
        Ok(Ok(()))
    }

    /// Adds the kind's own changes, refusing references that can't be made.
    fn add_changes(
        _changes: &mut Self::Changes,
        _id: Uuid,
        _owner: Owner,
        _record: Option<&Self>,
        _before: &Self::Before,
        _write: &mut Self::Write,
    ) -> impl Future<Output = laravel::Result<Result<(), Self::Refusal>>> + Send {
        async { Ok(Ok(())) }
    }

    fn plan(
        _changes: &Self::Changes,
        _record: Option<&Self>,
        _before: &Self::Before,
        _eligibility: &Eligibility<'_>,
        shared: [Outcome; 5],
    ) -> KindPlan<Self::Plan> {
        KindPlan {
            own: Self::Plan::default(),
            outcomes: shared.to_vec(),
            skipped: Vec::new(),
        }
    }

    /// Refuses applying a reference that can no longer be made, and leaves it out of an undo.
    fn check_plan(
        _plan: &mut Self::Plan,
        _id: Uuid,
        _park_id: Option<Uuid>,
        _record: Option<&Self>,
        _direction: Direction,
        _skipped: &mut Vec<String>,
    ) -> impl Future<Output = laravel::Result<()>> + Send {
        async { Ok(()) }
    }

    fn has_own_writes(_plan: &Self::Plan) -> bool {
        false
    }

    /// The kind's own values to write when applying or undoing.
    fn resolve(
        _plan: Self::Plan,
        _record: Option<&Self>,
        _before: &Self::Before,
    ) -> laravel::Result<Self::Write> {
        Ok(Self::Write::default())
    }

    /// Refuses removing a record that others still name.
    fn check_remove(_id: Uuid) -> impl Future<Output = laravel::Result<()>> + Send {
        async { Ok(()) }
    }
}

// See ADR 0012 and ADR 0024.
pub(crate) async fn save<K: Kind>(
    target: Option<(Uuid, i64)>,
    contributor_id: i64,
    save: Save<K::New, K::Change>,
) -> laravel::Result<SaveResult<K, K::Refusal>> {
    save_revision(
        target.map(|(id, version)| (id, Some(version))),
        Some(contributor_id),
        save,
    )
    .await
}

pub(crate) async fn save_as_system<K: Kind>(
    target: Option<Uuid>,
    save: Save<K::New, K::Change>,
) -> laravel::Result<SaveResult<K, K::Refusal>> {
    save_revision(target.map(|id| (id, None)), None, save).await
}

async fn save_revision<K: Kind>(
    target: Option<(Uuid, Option<i64>)>,
    contributor_id: Option<i64>,
    save: Save<K::New, K::Change>,
) -> laravel::Result<SaveResult<K, K::Refusal>> {
    db::transaction(async move |_| {
        let pending = if let Some(contributor_id) = contributor_id {
            let author = User::query()
                .filter(User::id.eq(contributor_id))
                .filter(User::email.is_not_null() & User::terms_accepted_at.is_not_null())
                .shared_lock()
                .first()
                .await?;
            let Some(author) = author.filter(User::has_completed_onboarding) else {
                return Ok(SaveResult::NotOnboarded);
            };
            // See ADR 0013.
            if author.banned_at.is_some() {
                return Ok(SaveResult::Banned);
            }
            if author.needs_terms() {
                return Ok(SaveResult::TermsOutdated);
            }
            author.review_passed_at.is_none()
        } else {
            false
        };
        let record = if let Some((id, version)) = target {
            let Some(record) = K::lock_row(id).await? else {
                return Ok(SaveResult::NotFound);
            };
            if version.is_some_and(|version| record.version() != version) {
                return Ok(SaveResult::Stale);
            }
            Some(record)
        } else {
            None
        };
        let id = record.as_ref().map_or_else(laravel::str::uuid7, Placed::id);
        let before = match record {
            Some(_) => K::load_before(id).await?,
            None => K::Before::default(),
        };
        let (placement, fields) = match (save, record.as_ref()) {
            (Save::Create(placement, fields), None) => (Ok(placement), Fields::New(fields)),
            (Save::History(edit), Some(current)) => (
                Placement::of(current, before.as_ref()).edit(edit),
                Fields::Unchanged,
            ),
            (
                Save::Details {
                    owner,
                    area_id,
                    fields,
                },
                Some(current),
            ) => (
                Placement::of(current, before.as_ref()).place(owner, area_id, K::MULTI_OWNER),
                Fields::Changed(fields),
            ),
            _ => return Ok(SaveResult::UnsupportedEdit),
        };
        let placement = match placement {
            Ok(placement) => placement,
            Err(refusal) => return Ok(SaveResult::Refused(refusal)),
        };
        if K::MULTI_OWNER
            && record
                .as_ref()
                .is_some_and(|record| record.owner() != placement.owner)
        {
            check_owner_change(K::MEMBER, id, "owner").await?;
        }
        let mut write = match K::prepare(record.as_ref(), fields) {
            Ok(write) => write,
            Err(refusal) => return Ok(SaveResult::KindRefused(refusal)),
        };
        if let Err(refusal) = placement.name() {
            return Ok(SaveResult::Refused(refusal));
        }
        if let Err(refusal) = K::validate(&mut write, &placement, &before)? {
            return Ok(refusal.into());
        }
        if let Err(refusal) = placement.check_names() {
            return Ok(SaveResult::Refused(refusal));
        }
        let placed =
            match PlacedChanges::between(record.as_ref(), before.as_ref(), &placement).await? {
                Ok(placed) => placed,
                Err(refusal) => return Ok(SaveResult::Refused(refusal)),
            };
        let core = Core {
            id,
            owner: placement.owner,
            area_id: placement.area_id,
            name: match placement.name() {
                Ok(name) => name.to_owned(),
                Err(refusal) => return Ok(SaveResult::Refused(refusal)),
            },
        };
        let mut changes = K::Changes::from(placed);
        if let Err(refusal) = K::add_changes(
            &mut changes,
            id,
            core.owner,
            record.as_ref(),
            &before,
            &mut write,
        )
        .await?
        {
            return Ok(SaveResult::KindRefused(refusal));
        }
        if changes.is_empty() {
            return Ok(SaveResult::Unchanged);
        }
        let (names, statuses) = changes.placed().histories_to_write(placement);
        let contributor_id = match contributor_id {
            Some(id) => id,
            None => User::system().await?.id,
        };
        create!(Revision {
            id: laravel::str::uuid7(),
            record_type: K::RECORD_TYPE,
            record_id: id,
            contributor_id,
            changes: Json(Map::deserialize(serde_json::to_value(changes)?)?),
            schema_version: K::Changes::SCHEMA_VERSION,
            accepted_at: (!pending).then(laravel::now),
        })
        .await?;
        if pending {
            return Ok(SaveResult::Pending);
        }
        let record = K::write(record, core, write).await?;
        K::write_histories(id, names, statuses).await?;
        K::RECORD_TYPE.record_change(id).await?;
        Ok(SaveResult::Saved(record))
    })
    .await
}

fn decode<K: Kind>(revision: &Revision) -> laravel::Result<K::Changes> {
    if revision.schema_version != K::Changes::SCHEMA_VERSION {
        return Err(laravel::abort_with(
            409,
            format!(
                "Unsupported {} Revision schema version {}",
                K::LABEL,
                revision.schema_version
            ),
        ));
    }
    Ok(K::Changes::deserialize(Value::Object(
        revision.changes.0.clone(),
    ))?)
}

struct Plan<P> {
    placed: PlacedPlan,
    own: P,
    skipped: Vec<String>,
}

fn plan<K: Kind>(
    revision: &Revision,
    record: Option<&K>,
    before: &K::Before,
    since: &[String],
    direction: Direction,
) -> laravel::Result<Plan<K::Plan>> {
    let changes = decode::<K>(revision)?;
    let eligibility = Eligibility {
        direction,
        superseded: &revision.superseded_fields.0,
        since,
    };
    let placed = changes
        .placed()
        .plan(record, before.as_ref(), direction, |field| {
            eligibility.eligible(field)
        });
    let kind = K::plan(
        &changes,
        record,
        before,
        &eligibility,
        placed.outcomes(changes.placed()),
    );
    let skipped = kind
        .outcomes
        .into_iter()
        .filter(|(field, changed, applied)| *changed && !applied && !eligibility.was_skipped(field))
        .map(|(field, _, _)| field.to_owned())
        .chain(kind.skipped)
        .collect();
    Ok(Plan {
        placed,
        own: kind.own,
        skipped,
    })
}

/// How the Revision log handles a [`Kind`].
pub(crate) struct Records<K>(pub PhantomData<K>);

struct Locked<K>(Option<K>);

struct Current<K: Kind> {
    record: K,
    before: K::Before,
    view: Value,
}

// See ADR 0012.
impl<K: Kind> RevisionRecord for Records<K> {
    fn label(&self) -> &'static str {
        K::LABEL
    }

    fn key(&self) -> &'static str {
        K::KEY
    }

    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription> {
        let changes = decode::<K>(revision)?;
        Ok(RevisionDescription {
            creation: changes.placed().is_creation(),
            changes: serde_json::to_value(&changes)?,
            proposed_name: changes
                .placed()
                .name
                .as_ref()
                .and_then(|name| name.to.clone()),
        })
    }

    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>> {
        Box::pin(
            async move { Ok(Box::new(Locked(K::lock_row(id).await?)) as Box<dyn LockedRecord>) },
        )
    }

    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()> {
        Box::pin(async move {
            K::check_remove(id).await?;
            check_not_member(K::MEMBER, id).await?;
            K::delete(id).await
        })
    }

    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>> {
        Box::pin(async move {
            Ok(K::find_many(ids)
                .await?
                .into_iter()
                .map(|record| (record.id(), record.name().to_owned()))
                .collect())
        })
    }

    fn current(
        &self,
        ids: HashSet<Uuid>,
    ) -> RecordQuery<'_, HashMap<Uuid, Box<dyn CurrentRecord>>> {
        Box::pin(async move {
            Ok(K::current(K::find_many(ids).await?)
                .await?
                .into_iter()
                .map(|(record, before, view)| {
                    let id = record.id();
                    let current = Current {
                        record,
                        before,
                        view,
                    };
                    (id, Box::new(current) as Box<dyn CurrentRecord>)
                })
                .collect())
        })
    }

    fn preview_creation(
        &self,
        revision: &Revision,
        since: &[String],
    ) -> laravel::Result<Vec<String>> {
        Ok(plan::<K>(
            revision,
            None,
            &K::Before::default(),
            since,
            Direction::Apply,
        )?
        .skipped)
    }
}

impl<K: Kind> CurrentRecord for Current<K> {
    fn name(&self) -> &str {
        self.record.name()
    }

    fn resource(&self) -> laravel::Result<Value> {
        Ok(self.view.clone())
    }

    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>> {
        let direction = if revision.accepted_at.is_some() {
            Direction::Undo
        } else {
            Direction::Apply
        };
        Ok(plan(revision, Some(&self.record), &self.before, since, direction)?.skipped)
    }
}

impl<K: Kind> LockedRecord for Locked<K> {
    fn exists(&self) -> bool {
        self.0.is_some()
    }

    fn apply<'a>(
        self: Box<Self>,
        revision: &'a Revision,
        since: &'a [String],
        direction: Direction,
    ) -> RecordQuery<'a, Vec<String>> {
        Box::pin(async move {
            let id = revision.record_id;
            let record = self.0;
            let before = match record {
                Some(_) => K::load_before(id).await?,
                None => K::Before::default(),
            };
            let mut plan = plan(revision, record.as_ref(), &before, since, direction)?;
            plan.placed
                .check_placement(
                    K::RECORD_TYPE,
                    record.as_ref(),
                    direction,
                    &mut plan.skipped,
                )
                .await?;
            let owner = plan.placed.owner(record.as_ref());
            if K::MULTI_OWNER
                && record
                    .as_ref()
                    .is_some_and(|record| Some(record.owner()) != owner)
            {
                check_owner_change(K::MEMBER, id, "revision").await?;
            }
            K::check_plan(
                &mut plan.own,
                id,
                owner.and_then(Owner::park_id),
                record.as_ref(),
                direction,
                &mut plan.skipped,
            )
            .await?;
            if plan.placed.has_writes() || K::has_own_writes(&plan.own) {
                let needs = |what| laravel::Error::msg(format!("A {} needs {what}", K::LABEL));
                let area_id = plan.placed.area_id(record.as_ref());
                let name = plan
                    .placed
                    .name
                    .or_else(|| record.as_ref().map(|record| record.name().to_owned()))
                    .ok_or_else(|| needs("a name"))?;
                let owner = owner.ok_or_else(|| needs("an owner"))?;
                let write = K::resolve(plan.own, record.as_ref(), &before)?;
                let core = Core {
                    id,
                    owner,
                    area_id,
                    name,
                };
                K::write(record, core, write).await?;
                K::write_histories(id, plan.placed.names, plan.placed.statuses).await?;
                K::RECORD_TYPE.record_change(id).await?;
            }
            Ok(plan.skipped)
        })
    }
}
