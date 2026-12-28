//! Ride Model and Name History models. See ADR 0024.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::http::resources::manufacturer::manufacturer_names;
use crate::http::resources::ride_model::RideModelResource;
use crate::models::{Category, DatePrecision, Manufacturer, PartialDate, Ride, User};

use super::coaster::{CoasterChanges, CoasterStats, RideModelCoaster};
use super::revision::{
    CurrentRecord, Direction, FieldChange, HistoryChange, LockedRecord, NameHistoryChange,
    NameHistoryEntry, RecordQuery, RecordType, Revision, RevisionDescription, RevisionRecord,
};

#[model]
pub struct RideModel {
    pub id: Uuid,
    pub name: String,
    pub manufacturer_id: Uuid,
    pub category: Option<Category>,
    pub min_height_cm: Option<i32>,
    pub max_height_cm: Option<i32>,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct RideModelNameHistory {
    pub id: i64,
    pub ride_model_id: Uuid,
    pub position: i32,
    pub name: String,
    pub first_used_date: Option<Date>,
    pub first_used_precision: Option<DatePrecision>,
}

pub(crate) async fn load_names(
    ids: Vec<Uuid>,
) -> laravel::Result<HashMap<Uuid, Vec<NameHistoryEntry>>> {
    let mut names = HashMap::<_, Vec<_>>::new();
    if !ids.is_empty() {
        for entry in RideModelNameHistory::query()
            .filter(RideModelNameHistory::ride_model_id.is_in(ids))
            .order_by(RideModelNameHistory::position)
            .get()
            .await?
        {
            names
                .entry(entry.ride_model_id)
                .or_default()
                .push(NameHistoryEntry {
                    name: entry.name,
                    first_used: PartialDate::read_stored(
                        entry.first_used_date,
                        entry.first_used_precision,
                    ),
                });
        }
    }
    Ok(names)
}

async fn read_names(id: Uuid) -> laravel::Result<Vec<NameHistoryEntry>> {
    Ok(load_names(vec![id]).await?.remove(&id).unwrap_or_default())
}

#[derive(Clone, Deserialize, Serialize)]
struct ManufacturerRef {
    id: Uuid,
    name: String,
}

#[derive(Clone, Copy, Default)]
pub struct RideModelStats {
    pub category: Option<Category>,
    pub min_height_cm: Option<i32>,
    pub max_height_cm: Option<i32>,
    pub coaster: Option<CoasterStats>,
}

impl From<&RideModel> for RideModelStats {
    fn from(record: &RideModel) -> Self {
        Self {
            category: record.category,
            min_height_cm: record.min_height_cm,
            max_height_cm: record.max_height_cm,
            coaster: None,
        }
    }
}

impl RideModelStats {
    fn valid_heights(self) -> bool {
        self.min_height_cm.is_none_or(|min| min > 0)
            && self.max_height_cm.is_none_or(|max| max > 0)
            && self
                .min_height_cm
                .zip(self.max_height_cm)
                .is_none_or(|(min, max)| min <= max)
    }
}

#[derive(Deserialize, Serialize)]
struct RideModelChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    manufacturer: Option<FieldChange<ManufacturerRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<FieldChange<Category>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_height_cm: Option<FieldChange<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_height_cm: Option<FieldChange<i32>>,
    #[serde(flatten)]
    coaster: CoasterChanges,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_history: Option<NameHistoryChange>,
}

impl RideModelChanges {
    const SCHEMA_VERSION: i32 = 1;

    fn decode(revision: &Revision) -> laravel::Result<Self> {
        if revision.schema_version != Self::SCHEMA_VERSION {
            return Err(laravel::abort_with(
                409,
                format!(
                    "Unsupported Ride Model Revision schema version {}",
                    revision.schema_version
                ),
            ));
        }
        Ok(Self::deserialize(Value::Object(
            revision.changes.0.clone(),
        ))?)
    }

    fn is_creation(&self) -> bool {
        self.name
            .as_ref()
            .is_some_and(|name| name.from.is_none() && name.to.is_some())
    }
}

pub enum RideModelSave {
    Create {
        names: Vec<NameHistoryEntry>,
        manufacturer_id: Uuid,
        stats: RideModelStats,
    },
    Rename(NameHistoryEntry),
    CorrectName(NameHistoryEntry),
    NameHistory(Vec<NameHistoryEntry>),
    Details(RideModelStats),
}

pub enum RideModelSaveResult {
    Saved(RideModel),
    Pending,
    NotFound,
    Stale,
    Unchanged,
    NotOnboarded,
    Banned,
    TermsOutdated,
    UnsupportedEdit,
    EmptyNameHistory,
    BlankName(usize),
    UnknownManufacturer,
    InvalidHeights,
}

impl RideModel {
    // See ADR 0012 and ADR 0024.
    pub async fn save_revision(
        target: Option<(Uuid, i64)>,
        contributor_id: i64,
        edit: RideModelSave,
    ) -> laravel::Result<RideModelSaveResult> {
        use RideModelSaveResult::*;

        db::transaction(async move |_| {
            let author = User::query()
                .filter(User::id.eq(contributor_id))
                .filter(User::email.is_not_null() & User::terms_accepted_at.is_not_null())
                .shared_lock()
                .first()
                .await?;
            let Some(author) = author.filter(User::has_completed_onboarding) else {
                return Ok(NotOnboarded);
            };
            // See ADR 0013.
            if author.banned_at.is_some() {
                return Ok(Banned);
            }
            if author.needs_terms() {
                return Ok(TermsOutdated);
            }
            let pending = author.review_passed_at.is_none();
            let ride_model = if let Some((id, version)) = target {
                let Some(ride_model) = lock_row(id).await? else {
                    return Ok(NotFound);
                };
                if ride_model.version != version {
                    return Ok(Stale);
                }
                Some(ride_model)
            } else {
                None
            };
            let id = ride_model
                .as_ref()
                .map_or_else(laravel::str::uuid7, |record| record.id);
            let before_names = if ride_model.is_some() {
                read_names(id).await?
            } else {
                Vec::new()
            };
            let before_name = ride_model.as_ref().map(|record| &record.name);
            let mut before_stats = ride_model
                .as_ref()
                .map(RideModelStats::from)
                .unwrap_or_default();
            if before_stats.category == Some(Category::Coaster) {
                before_stats.coaster = RideModelCoaster::load_stats(vec![id]).await?.remove(&id);
            }
            let (names, manufacturer, mut stats) = match (edit, ride_model.is_some()) {
                (
                    RideModelSave::Create {
                        names,
                        manufacturer_id,
                        stats,
                    },
                    false,
                ) => {
                    let Some(manufacturer) = lock_manufacturer(manufacturer_id).await? else {
                        return Ok(UnknownManufacturer);
                    };
                    (
                        names,
                        Some(ManufacturerRef {
                            id: manufacturer.id,
                            name: manufacturer.name,
                        }),
                        stats,
                    )
                }
                (RideModelSave::Rename(entry), true) => {
                    let mut names = before_names.clone();
                    names.push(entry);
                    (names, None, before_stats)
                }
                (RideModelSave::CorrectName(entry), true) => {
                    let mut names = before_names.clone();
                    let Some(last) = names.last_mut() else {
                        return Ok(EmptyNameHistory);
                    };
                    *last = entry;
                    (names, None, before_stats)
                }
                (RideModelSave::NameHistory(names), true) => (names, None, before_stats),
                (RideModelSave::Details(stats), true) => (before_names.clone(), None, stats),
                _ => return Ok(UnsupportedEdit),
            };
            if !stats.valid_heights() {
                return Ok(InvalidHeights);
            }
            // See ADR 0005.
            if stats.category == Some(Category::Coaster) {
                stats.coaster = stats.coaster.or(before_stats.coaster).map(CoasterStats::validate).transpose()?;
            } else if stats.coaster.is_some() {
                laravel::validation::invalid!(coaster => "Coaster stats can only be recorded for a Roller Coaster.");
            }
            let Some(last) = names.last() else {
                return Ok(EmptyNameHistory);
            };
            if let Some(index) = names.iter().position(|entry| entry.name.trim().is_empty()) {
                return Ok(BlankName(index));
            }
            let name = last.name.clone();
            let changes = RideModelChanges {
                name: FieldChange::between(before_name, &name),
                manufacturer: manufacturer.clone().map(|to| FieldChange {
                    from: None,
                    to: Some(to),
                }),
                category: optional_change(before_stats.category, stats.category),
                min_height_cm: optional_change(before_stats.min_height_cm, stats.min_height_cm),
                max_height_cm: optional_change(before_stats.max_height_cm, stats.max_height_cm),
                coaster: CoasterChanges::between(before_stats.coaster.unwrap_or_default(), stats.coaster.unwrap_or_default()),
                name_history: HistoryChange::between(&before_names, &names),
            };
            if changes.name.is_none()
                && changes.manufacturer.is_none()
                && changes.category.is_none()
                && changes.min_height_cm.is_none()
                && changes.max_height_cm.is_none()
                && changes.coaster.is_empty()
                && changes.name_history.is_none()
            {
                return Ok(Unchanged);
            }
            let history = changes.name_history.is_some().then_some(names);
            create!(Revision {
                id: laravel::str::uuid7(),
                record_type: RecordType::RideModel,
                record_id: id,
                contributor_id,
                changes: Json(Map::deserialize(serde_json::to_value(changes)?)?),
                schema_version: RideModelChanges::SCHEMA_VERSION,
                accepted_at: (!pending).then(laravel::now),
            })
            .await?;
            if pending {
                return Ok(Pending);
            }
            Ok(Saved(
                Self::write_revision(
                    id,
                    ride_model,
                    name,
                    manufacturer.map(|record| record.id),
                    stats,
                    history,
                )
                .await?,
            ))
        })
        .await
    }

    async fn write_revision(
        id: Uuid,
        ride_model: Option<Self>,
        name: String,
        manufacturer_id: Option<Uuid>,
        stats: RideModelStats,
        names: Option<Vec<NameHistoryEntry>>,
    ) -> laravel::Result<Self> {
        // See ADR 0006.
        let RideModelStats {
            category,
            min_height_cm,
            max_height_cm,
            coaster,
        } = stats;
        let ride_model = if let Some(mut ride_model) = ride_model {
            // See ADR 0005.
            if ride_model.category == Some(Category::Coaster) && category != Some(Category::Coaster)
            {
                RideModelCoaster::write(id, CoasterStats::default()).await?;
            }
            let version = ride_model.version + 1;
            update!(ride_model {
                name,
                category,
                min_height_cm,
                max_height_cm,
                version
            })
            .await?;
            ride_model
        } else {
            let manufacturer_id = manufacturer_id
                .ok_or_else(|| laravel::Error::msg("A Ride Model needs a Manufacturer"))?;
            create!(RideModel {
                id,
                name,
                manufacturer_id,
                category,
                min_height_cm,
                max_height_cm
            })
            .await?
        };
        if category == Some(Category::Coaster) {
            RideModelCoaster::write(id, coaster.unwrap_or_default()).await?;
        }
        if let Some(names) = names {
            RideModelNameHistory::query()
                .filter(RideModelNameHistory::ride_model_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in names.into_iter().enumerate() {
                let (first_used_date, first_used_precision) =
                    entry.first_used.map(PartialDate::to_stored).unzip();
                create!(RideModelNameHistory {
                    ride_model_id: id,
                    position: position as i32,
                    name: entry.name,
                    first_used_date,
                    first_used_precision,
                })
                .await?;
            }
        }
        RecordType::RideModel.record_change(id).await?;
        Ok(ride_model)
    }
}

fn optional_change<T: Eq>(from: Option<T>, to: Option<T>) -> Option<FieldChange<T>> {
    (from != to).then_some(FieldChange { from, to })
}

async fn lock_manufacturer(id: Uuid) -> laravel::Result<Option<Manufacturer>> {
    Manufacturer::query()
        .filter(Manufacturer::id.eq(id))
        .shared_lock()
        .first()
        .await
}

pub(crate) async fn lock_reference(id: Uuid) -> laravel::Result<Option<RideModel>> {
    RideModel::query()
        .filter(RideModel::id.eq(id))
        .shared_lock()
        .first()
        .await
}

async fn lock_row(id: Uuid) -> laravel::Result<Option<RideModel>> {
    RideModel::query()
        .filter(RideModel::id.eq(id))
        .lock_for_update()
        .first()
        .await
}

pub(super) struct RideModelRevisionRecord;

struct LockedRideModel(Option<RideModel>);

struct CurrentRideModel {
    ride_model: RideModel,
    manufacturer_name: String,
    names: Vec<NameHistoryEntry>,
    coaster: CoasterStats,
}

// See ADR 0012.
impl RevisionRecord for RideModelRevisionRecord {
    fn label(&self) -> &'static str {
        "Ride Model"
    }

    fn key(&self) -> &'static str {
        "ride_model"
    }

    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription> {
        let changes = RideModelChanges::decode(revision)?;
        Ok(RevisionDescription {
            creation: changes.is_creation(),
            changes: serde_json::to_value(&changes)?,
            proposed_name: changes.name.and_then(|name| name.to),
        })
    }

    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>> {
        Box::pin(async move {
            Ok(Box::new(LockedRideModel(lock_row(id).await?)) as Box<dyn LockedRecord>)
        })
    }

    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()> {
        Box::pin(async move {
            let rides = Ride::query()
                .filter(Ride::ride_model_id.eq(id))
                .order_by(Ride::name)
                .order_by(Ride::id)
                .get()
                .await?;
            if !rides.is_empty() {
                let names = rides
                    .iter()
                    .map(|ride| ride.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                laravel::validation::invalid!(
                    revision => format!(
                        "These Rides still name this Ride Model: {names}. Change or clear their Ride Model first."
                    )
                );
            }
            RideModel::query()
                .filter(RideModel::id.eq(id))
                .delete()
                .await?;
            Ok(())
        })
    }

    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>> {
        Box::pin(async move {
            Ok(RideModel::query()
                .find_many(ids)
                .await?
                .into_iter()
                .map(|record| (record.id, record.name))
                .collect())
        })
    }

    fn current(
        &self,
        ids: HashSet<Uuid>,
    ) -> RecordQuery<'_, HashMap<Uuid, Box<dyn CurrentRecord>>> {
        Box::pin(async move {
            let records = RideModel::query().find_many(ids).await?;
            let manufacturers = manufacturer_names(
                records
                    .iter()
                    .map(|record| record.manufacturer_id)
                    .collect(),
            )
            .await?;
            let mut names = load_names(records.iter().map(|record| record.id).collect()).await?;
            let mut coasters = RideModelCoaster::load_stats(
                records
                    .iter()
                    .filter(|record| record.category == Some(Category::Coaster))
                    .map(|record| record.id)
                    .collect(),
            )
            .await?;
            Ok(records
                .into_iter()
                .filter_map(|ride_model| {
                    let id = ride_model.id;
                    let names = names.remove(&id).unwrap_or_default();
                    let manufacturer_name = manufacturers.get(&ride_model.manufacturer_id)?.clone();
                    Some((
                        id,
                        Box::new(CurrentRideModel {
                            ride_model,
                            manufacturer_name,
                            names,
                            coaster: coasters.remove(&id).unwrap_or_default(),
                        }) as Box<dyn CurrentRecord>,
                    ))
                })
                .collect())
        })
    }

    fn preview_creation(
        &self,
        revision: &Revision,
        since: &[String],
    ) -> laravel::Result<Vec<String>> {
        Ok(plan_revision(
            revision,
            None,
            &[],
            CoasterStats::default(),
            since,
            Direction::Apply,
        )?
        .skipped)
    }
}

impl CurrentRecord for CurrentRideModel {
    fn name(&self) -> &str {
        &self.ride_model.name
    }

    fn resource(&self) -> laravel::Result<Value> {
        Ok(serde_json::to_value(RideModelResource::from_ride_model(
            &self.ride_model,
            &self.manufacturer_name,
            &self.names,
            self.coaster,
        ))?)
    }

    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>> {
        Ok(plan_revision(
            revision,
            Some(&self.ride_model),
            &self.names,
            self.coaster,
            since,
            if revision.accepted_at.is_some() {
                Direction::Undo
            } else {
                Direction::Apply
            },
        )?
        .skipped)
    }
}

impl LockedRecord for LockedRideModel {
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
            let names = if self.0.is_some() {
                read_names(id).await?
            } else {
                Vec::new()
            };
            let before_coaster = if self
                .0
                .as_ref()
                .is_some_and(|record| record.category == Some(Category::Coaster))
            {
                RideModelCoaster::load_stats(vec![id])
                    .await?
                    .remove(&id)
                    .unwrap_or_default()
            } else {
                CoasterStats::default()
            };
            let plan = plan_revision(
                revision,
                self.0.as_ref(),
                &names,
                before_coaster,
                since,
                direction,
            )?;
            if let Some(manufacturer) = plan.manufacturer
                && lock_manufacturer(manufacturer).await?.is_none()
            {
                laravel::validation::invalid!(manufacturer => "Choose an existing Manufacturer.");
            }
            if plan.name.is_some()
                || plan.category.is_some()
                || plan.min_height_cm.is_some()
                || plan.max_height_cm.is_some()
                || plan.coaster != before_coaster
                || plan.names.is_some()
            {
                let name = plan
                    .name
                    .or_else(|| self.0.as_ref().map(|record| record.name.clone()))
                    .ok_or_else(|| laravel::Error::msg("A Ride Model needs a name"))?;
                let before = self
                    .0
                    .as_ref()
                    .map(RideModelStats::from)
                    .unwrap_or_default();
                let stats = RideModelStats {
                    category: plan.category.unwrap_or(before.category),
                    min_height_cm: plan.min_height_cm.unwrap_or(before.min_height_cm),
                    max_height_cm: plan.max_height_cm.unwrap_or(before.max_height_cm),
                    coaster: Some(plan.coaster),
                };
                RideModel::write_revision(id, self.0, name, plan.manufacturer, stats, plan.names)
                    .await?;
            }
            Ok(plan.skipped)
        })
    }
}

struct RevisionPlan {
    name: Option<String>,
    manufacturer: Option<Uuid>,
    category: Option<Option<Category>>,
    min_height_cm: Option<Option<i32>>,
    max_height_cm: Option<Option<i32>>,
    coaster: CoasterStats,
    names: Option<Vec<NameHistoryEntry>>,
    skipped: Vec<String>,
}

fn plan_revision(
    revision: &Revision,
    ride_model: Option<&RideModel>,
    before_names: &[NameHistoryEntry],
    before_coaster: CoasterStats,
    since: &[String],
    direction: Direction,
) -> laravel::Result<RevisionPlan> {
    let changes = RideModelChanges::decode(revision)?;
    let undo = direction == Direction::Undo;
    let was_skipped = |field: &str| {
        undo && revision
            .superseded_fields
            .0
            .iter()
            .any(|skipped| skipped == field)
    };
    let eligible =
        |field: &str| !was_skipped(field) && !since.iter().any(|changed| changed == field);
    fn value<T: Eq + Clone>(
        eligible: bool,
        undo: bool,
        change: &FieldChange<T>,
        current: Option<&T>,
    ) -> Option<Option<T>> {
        let (from, to) = if undo {
            (&change.to, &change.from)
        } else {
            (&change.from, &change.to)
        };
        (eligible && current == from.as_ref()).then(|| to.clone())
    }
    let mut name = changes
        .name
        .as_ref()
        .and_then(|change| {
            value(
                eligible("name"),
                undo,
                change,
                ride_model.map(|record| &record.name),
            )
        })
        .flatten();
    let manufacturer = changes
        .manufacturer
        .as_ref()
        .and_then(|change| change.to.as_ref())
        .map(|record| record.id);
    let before = ride_model.map(RideModelStats::from).unwrap_or_default();
    let mut category = changes
        .category
        .as_ref()
        .and_then(|change| value(eligible("category"), undo, change, before.category.as_ref()));
    let mut min_height_cm = changes.min_height_cm.as_ref().and_then(|change| {
        value(
            eligible("min_height_cm"),
            undo,
            change,
            before.min_height_cm.as_ref(),
        )
    });
    let mut max_height_cm = changes.max_height_cm.as_ref().and_then(|change| {
        value(
            eligible("max_height_cm"),
            undo,
            change,
            before.max_height_cm.as_ref(),
        )
    });
    if !(RideModelStats {
        category: None,
        min_height_cm: min_height_cm.unwrap_or(before.min_height_cm),
        max_height_cm: max_height_cm.unwrap_or(before.max_height_cm),
        coaster: None,
    })
    .valid_heights()
    {
        min_height_cm = None;
        max_height_cm = None;
    }
    let mut names = changes
        .name_history
        .as_ref()
        .filter(|_| eligible("name_history"))
        .and_then(|change| {
            if undo {
                change.reverted_from(before_names)
            } else {
                change.applied_to(before_names)
            }
        });
    if (changes.name.is_some() && name.is_none())
        || (changes.name_history.is_some() && names.is_none())
    {
        name = None;
        names = None;
    }
    let target_is_coaster = category.unwrap_or(before.category) == Some(Category::Coaster);
    let (coaster, coaster_skipped) = changes.coaster.plan(
        before_coaster,
        target_is_coaster,
        undo,
        eligible,
        was_skipped,
    );
    // See ADR 0005. Do not move away from Coaster if a later Revision keeps any stats.
    let (coaster, coaster_skipped) = if !target_is_coaster && !coaster.is_empty() {
        category = None;
        changes
            .coaster
            .plan(before_coaster, false, undo, |_| false, was_skipped)
    } else {
        (coaster, coaster_skipped)
    };
    let skipped = [
        ("name", changes.name.is_some(), name.is_some()),
        ("category", changes.category.is_some(), category.is_some()),
        (
            "min_height_cm",
            changes.min_height_cm.is_some(),
            min_height_cm.is_some(),
        ),
        (
            "max_height_cm",
            changes.max_height_cm.is_some(),
            max_height_cm.is_some(),
        ),
        (
            "name_history",
            changes.name_history.is_some(),
            names.is_some(),
        ),
    ]
    .into_iter()
    .filter(|(field, changed, applied)| *changed && !applied && !was_skipped(field))
    .map(|(field, _, _)| field.to_owned())
    .chain(coaster_skipped)
    .collect();
    Ok(RevisionPlan {
        name,
        manufacturer,
        category,
        min_height_cm,
        max_height_cm,
        coaster,
        names,
        skipped,
    })
}
