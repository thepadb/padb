//! Ride, Category, Name History and Status History models. See ADR 0004, ADR 0005 and ADR 0024.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use laravel::validation::invalid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::http::resources::manufacturer::manufacturer_names;
use crate::http::resources::ride::{RideRelocations, RideResource, load_relocations};
use crate::http::resources::ride_model::ride_model_names;
use crate::models::{
    Area, DatePrecision, Manufacturer, Park, ParkStatus, PartialDate, StatusHistoryEntry, User,
};

use super::coaster::{CoasterChanges, CoasterStats, RideCoaster};
use super::revision::{
    CurrentRecord, Direction, FieldChange, HistoryChange, LockedRecord, NameHistoryChange,
    NameHistoryEntry, RecordQuery, RecordType, Revision, RevisionDescription, RevisionRecord,
};
use super::ride_model::lock_reference;

/// The broad kind of Ride. See ADR 0005 and ADR 0024.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Enum, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Coaster,
    Flat,
    Dark,
    Water,
    Transport,
}

impl Category {
    pub fn parse(value: &str) -> Option<Self> {
        serde_json::from_value(Value::String(value.to_owned())).ok()
    }
}

#[model]
pub struct Ride {
    pub id: Uuid,
    pub park_id: Uuid,
    pub area_id: Option<Uuid>,
    pub manufacturer_id: Option<Uuid>,
    pub ride_model_id: Option<Uuid>,
    pub relocated_from: Option<Uuid>,
    pub name: String,
    pub category: Category,
    pub min_height_cm: Option<i32>,
    pub max_height_cm: Option<i32>,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct RideNameHistory {
    pub id: i64,
    pub ride_id: Uuid,
    pub position: i32,
    pub name: String,
    pub first_used_date: Option<Date>,
    pub first_used_precision: Option<DatePrecision>,
}

#[model]
pub struct RideStatusHistory {
    pub id: i64,
    pub ride_id: Uuid,
    pub position: i32,
    pub status: ParkStatus,
    pub began_date: Option<Date>,
    pub began_precision: Option<DatePrecision>,
}

impl From<RideNameHistory> for NameHistoryEntry {
    fn from(entry: RideNameHistory) -> Self {
        Self {
            name: entry.name,
            first_used: PartialDate::read_stored(entry.first_used_date, entry.first_used_precision),
        }
    }
}

impl From<RideStatusHistory> for StatusHistoryEntry {
    fn from(entry: RideStatusHistory) -> Self {
        Self {
            status: entry.status,
            began: PartialDate::read_stored(entry.began_date, entry.began_precision),
        }
    }
}

#[derive(Default)]
pub(crate) struct RideDetails {
    pub names: Vec<NameHistoryEntry>,
    pub statuses: Vec<StatusHistoryEntry>,
    pub coaster: CoasterStats,
}

impl RideDetails {
    pub(crate) async fn load(ids: Vec<Uuid>) -> laravel::Result<HashMap<Uuid, Self>> {
        let mut details = HashMap::<Uuid, Self>::new();
        if ids.is_empty() {
            return Ok(details);
        }
        for (id, coaster) in RideCoaster::load_stats(ids.clone()).await? {
            details.entry(id).or_default().coaster = coaster;
        }
        for entry in RideNameHistory::query()
            .filter(RideNameHistory::ride_id.is_in(ids.clone()))
            .order_by(RideNameHistory::position)
            .get()
            .await?
        {
            details
                .entry(entry.ride_id)
                .or_default()
                .names
                .push(entry.into());
        }
        for entry in RideStatusHistory::query()
            .filter(RideStatusHistory::ride_id.is_in(ids))
            .order_by(RideStatusHistory::position)
            .get()
            .await?
        {
            details
                .entry(entry.ride_id)
                .or_default()
                .statuses
                .push(entry.into());
        }
        Ok(details)
    }
}

async fn read_details(id: Uuid) -> laravel::Result<RideDetails> {
    Ok(RideDetails::load(vec![id])
        .await?
        .remove(&id)
        .unwrap_or_default())
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct NamedRef {
    id: Uuid,
    name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
struct RideChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    park: Option<FieldChange<NamedRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<FieldChange<Category>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    area: Option<FieldChange<NamedRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    manufacturer: Option<FieldChange<NamedRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ride_model: Option<FieldChange<NamedRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    relocated_from: Option<FieldChange<NamedRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_height_cm: Option<FieldChange<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_height_cm: Option<FieldChange<i32>>,
    #[serde(flatten)]
    coaster: CoasterChanges,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_history: Option<NameHistoryChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_history: Option<HistoryChange<StatusHistoryEntry>>,
}

impl RideChanges {
    const SCHEMA_VERSION: i32 = 1;

    fn decode(revision: &Revision) -> laravel::Result<Self> {
        if revision.schema_version != Self::SCHEMA_VERSION {
            return Err(laravel::abort_with(
                409,
                format!(
                    "Unsupported Ride Revision schema version {}",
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

    fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.park.is_none()
            && self.category.is_none()
            && self.area.is_none()
            && self.manufacturer.is_none()
            && self.ride_model.is_none()
            && self.relocated_from.is_none()
            && self.min_height_cm.is_none()
            && self.max_height_cm.is_none()
            && self.coaster.is_empty()
            && self.name_history.is_none()
            && self.status_history.is_none()
    }
}

pub enum RideSave {
    Create {
        park_id: Uuid,
        area_id: Option<Uuid>,
        manufacturer_id: Option<Uuid>,
        ride_model_id: Option<Uuid>,
        relocated_from: Option<Uuid>,
        category: Category,
        names: Vec<NameHistoryEntry>,
        statuses: Vec<StatusHistoryEntry>,
        min_height_cm: Option<i32>,
        max_height_cm: Option<i32>,
        coaster: Option<CoasterStats>,
    },
    Rename(NameHistoryEntry),
    CorrectName(NameHistoryEntry),
    NameHistory(Vec<NameHistoryEntry>),
    AddStatus(StatusHistoryEntry),
    CorrectStatus(StatusHistoryEntry),
    StatusHistory(Vec<StatusHistoryEntry>),
    Details {
        park_id: Option<Uuid>,
        category: Option<Category>,
        area_id: Option<Option<Uuid>>,
        manufacturer_id: Option<Option<Uuid>>,
        ride_model_id: Option<Option<Uuid>>,
        relocated_from: Option<Option<Uuid>>,
        min_height_cm: Option<Option<i32>>,
        max_height_cm: Option<Option<i32>>,
        coaster: Option<CoasterStats>,
    },
}

pub enum RideSaveResult {
    Saved(Ride),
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
    EmptyStatusHistory,
    UnknownPark,
    InvalidArea,
    UnknownManufacturer,
    UnknownRideModel,
    RideModelManufacturerMismatch,
    ParkImmutable,
    CategoryImmutable,
    InvalidMinHeight,
    InvalidMaxHeight,
    HeightRangeInverted,
}

fn optional_change<T: Eq + Clone>(from: Option<T>, to: Option<T>) -> Option<FieldChange<T>> {
    (from != to).then_some(FieldChange { from, to })
}

struct WriteRide {
    id: Uuid,
    ride: Option<Ride>,
    park_id: Uuid,
    area_id: Option<Uuid>,
    manufacturer_id: Option<Uuid>,
    ride_model_id: Option<Uuid>,
    relocated_from: Option<Uuid>,
    name: String,
    category: Category,
    min_height_cm: Option<i32>,
    max_height_cm: Option<i32>,
    coaster: CoasterStats,
    names: Option<Vec<NameHistoryEntry>>,
    statuses: Option<Vec<StatusHistoryEntry>>,
}

impl Ride {
    // See ADR 0004, ADR 0012 and ADR 0024.
    pub async fn save_revision(
        target: Option<(Uuid, i64)>,
        contributor_id: i64,
        edit: RideSave,
    ) -> laravel::Result<RideSaveResult> {
        use RideSaveResult::*;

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
            let ride = if let Some((id, version)) = target {
                let Some(ride) = lock_row(id).await? else {
                    return Ok(NotFound);
                };
                if ride.version != version {
                    return Ok(Stale);
                }
                Some(ride)
            } else {
                None
            };
            let id = ride
                .as_ref()
                .map_or_else(laravel::str::uuid7, |record| record.id);
            let before = if ride.is_some() {
                read_details(id).await?
            } else {
                RideDetails::default()
            };
            let before_name = ride.as_ref().map(|record| &record.name);
            let before_category = ride.as_ref().map(|record| record.category);
            let before_area = ride.as_ref().and_then(|record| record.area_id);
            let before_manufacturer = ride.as_ref().and_then(|record| record.manufacturer_id);
            let before_ride_model = ride.as_ref().and_then(|record| record.ride_model_id);
            let before_relocated_from = ride.as_ref().and_then(|record| record.relocated_from);
            let before_min_height = ride.as_ref().and_then(|record| record.min_height_cm);
            let before_max_height = ride.as_ref().and_then(|record| record.max_height_cm);
            let coaster_input = match &edit {
                RideSave::Create { coaster, .. } | RideSave::Details { coaster, .. } => *coaster,
                _ => None,
            };

            let mut manufacturer_id = match &edit {
                RideSave::Create {
                    manufacturer_id, ..
                } => *manufacturer_id,
                RideSave::Details {
                    manufacturer_id, ..
                } => manufacturer_id.unwrap_or(before_manufacturer),
                _ => before_manufacturer,
            };
            let ride_model_id = match &edit {
                RideSave::Create { ride_model_id, .. } => *ride_model_id,
                RideSave::Details { ride_model_id, .. } => {
                    ride_model_id.unwrap_or(before_ride_model)
                }
                _ => before_ride_model,
            };
            let relocated_from = match &edit {
                RideSave::Create { relocated_from, .. } => *relocated_from,
                RideSave::Details { relocated_from, .. } => {
                    relocated_from.unwrap_or(before_relocated_from)
                }
                _ => before_relocated_from,
            };
            let (park_id, area_id, category, names, statuses, min_height_cm, max_height_cm) =
                match (edit, ride.as_ref()) {
                    (
                        RideSave::Create {
                            park_id,
                            area_id,
                            category,
                            names,
                            statuses,
                            min_height_cm,
                            max_height_cm,
                            ..
                        },
                        None,
                    ) => (
                        park_id,
                        area_id,
                        category,
                        names,
                        statuses,
                        min_height_cm,
                        max_height_cm,
                    ),
                    (RideSave::Rename(entry), Some(current)) => {
                        let mut names = before.names.clone();
                        names.push(entry);
                        (
                            current.park_id,
                            current.area_id,
                            current.category,
                            names,
                            before.statuses.clone(),
                            current.min_height_cm,
                            current.max_height_cm,
                        )
                    }
                    (RideSave::CorrectName(entry), Some(current)) => {
                        let mut names = before.names.clone();
                        let Some(last) = names.last_mut() else {
                            return Ok(EmptyNameHistory);
                        };
                        *last = entry;
                        (
                            current.park_id,
                            current.area_id,
                            current.category,
                            names,
                            before.statuses.clone(),
                            current.min_height_cm,
                            current.max_height_cm,
                        )
                    }
                    (RideSave::NameHistory(names), Some(current)) => (
                        current.park_id,
                        current.area_id,
                        current.category,
                        names,
                        before.statuses.clone(),
                        current.min_height_cm,
                        current.max_height_cm,
                    ),
                    (RideSave::AddStatus(entry), Some(current)) => {
                        let mut statuses = before.statuses.clone();
                        statuses.push(entry);
                        (
                            current.park_id,
                            current.area_id,
                            current.category,
                            before.names.clone(),
                            statuses,
                            current.min_height_cm,
                            current.max_height_cm,
                        )
                    }
                    (RideSave::CorrectStatus(entry), Some(current)) => {
                        let mut statuses = before.statuses.clone();
                        let Some(last) = statuses.last_mut() else {
                            return Ok(EmptyStatusHistory);
                        };
                        *last = entry;
                        (
                            current.park_id,
                            current.area_id,
                            current.category,
                            before.names.clone(),
                            statuses,
                            current.min_height_cm,
                            current.max_height_cm,
                        )
                    }
                    (RideSave::StatusHistory(statuses), Some(current)) => (
                        current.park_id,
                        current.area_id,
                        current.category,
                        before.names.clone(),
                        statuses,
                        current.min_height_cm,
                        current.max_height_cm,
                    ),
                    (
                        RideSave::Details {
                            park_id,
                            category,
                            area_id,
                            min_height_cm,
                            max_height_cm,
                            ..
                        },
                        Some(current),
                    ) => {
                        // See ADR 0004.
                        if park_id.is_some_and(|next| next != current.park_id) {
                            return Ok(ParkImmutable);
                        }
                        if category.is_some_and(|next| next != current.category) {
                            return Ok(CategoryImmutable);
                        }
                        (
                            current.park_id,
                            area_id.unwrap_or(current.area_id),
                            current.category,
                            before.names.clone(),
                            before.statuses.clone(),
                            min_height_cm.unwrap_or(current.min_height_cm),
                            max_height_cm.unwrap_or(current.max_height_cm),
                        )
                    }
                    _ => return Ok(UnsupportedEdit),
                };

            let Some(last) = names.last() else {
                return Ok(EmptyNameHistory);
            };
            // See ADR 0005.
            if coaster_input.is_some() && category != Category::Coaster {
                invalid!(coaster => "Coaster stats can only be recorded for a Roller Coaster.");
            }
            let coaster = coaster_input.unwrap_or(before.coaster).validate()?;
            if let Some(index) = names.iter().position(|entry| entry.name.trim().is_empty()) {
                return Ok(BlankName(index));
            }
            if min_height_cm.is_some_and(|height| height <= 0) {
                return Ok(InvalidMinHeight);
            }
            if max_height_cm.is_some_and(|height| height <= 0) {
                return Ok(InvalidMaxHeight);
            }
            if let (Some(min), Some(max)) = (min_height_cm, max_height_cm)
                && min > max
            {
                return Ok(HeightRangeInverted);
            }

            let park_ref = if ride.is_none() {
                let Some(park_record) = Park::query()
                    .filter(Park::id.eq(park_id))
                    .shared_lock()
                    .first()
                    .await?
                else {
                    return Ok(UnknownPark);
                };
                Some(NamedRef {
                    id: park_record.id,
                    name: park_record.name,
                })
            } else {
                None
            };
            let new_area_ref = if let Some(area) = area_id
                && (ride.is_none() || before_area != Some(area))
            {
                let Some(area_record) = Area::query()
                    .filter(Area::id.eq(area))
                    .filter(Area::park_id.eq(park_id))
                    .shared_lock()
                    .first()
                    .await?
                else {
                    return Ok(InvalidArea);
                };
                Some(NamedRef {
                    id: area_record.id,
                    name: area_record.name,
                })
            } else {
                None
            };
            let old_area_ref = if let Some(old_id) = before_area
                && before_area != area_id
            {
                Area::find(old_id).await?.map(|area| NamedRef {
                    id: area.id,
                    name: area.name,
                })
            } else {
                None
            };

            let name = last.name.clone();
            // See ADR 0006.
            let ride_model_record = if let Some(id) = ride_model_id {
                let Some(record) = lock_reference(id).await? else {
                    return Ok(UnknownRideModel);
                };
                if manufacturer_id.is_some_and(|id| id != record.manufacturer_id) {
                    return Ok(RideModelManufacturerMismatch);
                }
                manufacturer_id = Some(record.manufacturer_id);
                Some(record)
            } else {
                None
            };
            let ride_model = if before_ride_model != ride_model_id {
                let from = if let Some(id) = before_ride_model {
                    super::RideModel::find(id).await?.map(|record| NamedRef {
                        id,
                        name: record.name,
                    })
                } else {
                    None
                };
                let to = ride_model_record.map(|record| NamedRef {
                    id: record.id,
                    name: record.name,
                });
                Some(FieldChange { from, to })
            } else {
                None
            };
            let manufacturer = if before_manufacturer != manufacturer_id {
                let to = if let Some(id) = manufacturer_id {
                    let Some(record) = lock_manufacturer(id).await? else {
                        return Ok(UnknownManufacturer);
                    };
                    Some(NamedRef {
                        id,
                        name: record.name,
                    })
                } else {
                    None
                };
                let from = if let Some(id) = before_manufacturer {
                    Manufacturer::find(id).await?.map(|record| NamedRef {
                        id,
                        name: record.name,
                    })
                } else {
                    None
                };
                Some(FieldChange { from, to })
            } else {
                None
            };
            let relocation = if before_relocated_from != relocated_from {
                let to = if let Some(source) = relocated_from {
                    let Some(record) = lock_relocation_source(id, park_id, source).await? else {
                        invalid!(relocated_from => RELOCATION_SOURCE_ERROR);
                    };
                    Some(record)
                } else {
                    None
                };
                let from = if let Some(source) = before_relocated_from {
                    Ride::find(source).await?.map(|record| NamedRef {
                        id: record.id,
                        name: record.name,
                    })
                } else {
                    None
                };
                Some(FieldChange { from, to })
            } else {
                None
            };
            let changes = RideChanges {
                name: FieldChange::between(before_name, &name),
                park: park_ref.map(|to| FieldChange {
                    from: None,
                    to: Some(to),
                }),
                category: FieldChange::between(before_category.as_ref(), &category),
                area: if before_area == area_id {
                    None
                } else {
                    Some(FieldChange {
                        from: old_area_ref,
                        to: new_area_ref,
                    })
                },
                manufacturer,
                ride_model,
                relocated_from: relocation,
                min_height_cm: optional_change(before_min_height, min_height_cm),
                max_height_cm: optional_change(before_max_height, max_height_cm),
                coaster: CoasterChanges::between(before.coaster, coaster),
                name_history: HistoryChange::between(&before.names, &names),
                status_history: HistoryChange::between(&before.statuses, &statuses),
            };
            if changes.is_empty() {
                return Ok(Unchanged);
            }
            let write_names = changes.name_history.is_some().then_some(names);
            let write_statuses = changes.status_history.is_some().then_some(statuses);
            create!(Revision {
                id: laravel::str::uuid7(),
                record_type: RecordType::Ride,
                record_id: id,
                contributor_id,
                changes: Json(Map::deserialize(serde_json::to_value(changes)?)?),
                schema_version: RideChanges::SCHEMA_VERSION,
                accepted_at: (!pending).then(laravel::now),
            })
            .await?;
            if pending {
                return Ok(Pending);
            }
            Ok(Saved(
                Self::write_revision(WriteRide {
                    id,
                    ride,
                    park_id,
                    area_id,
                    manufacturer_id,
                    ride_model_id,
                    relocated_from,
                    name,
                    category,
                    min_height_cm,
                    max_height_cm,
                    coaster,
                    names: write_names,
                    statuses: write_statuses,
                })
                .await?,
            ))
        })
        .await
    }

    async fn write_revision(write: WriteRide) -> laravel::Result<Self> {
        let WriteRide {
            id,
            ride,
            park_id,
            area_id,
            manufacturer_id,
            ride_model_id,
            relocated_from,
            name,
            category,
            min_height_cm,
            max_height_cm,
            coaster,
            names,
            statuses,
        } = write;
        let ride = if let Some(mut ride) = ride {
            let version = ride.version + 1;
            update!(ride {
                area_id,
                manufacturer_id,
                ride_model_id,
                relocated_from,
                name,
                min_height_cm,
                max_height_cm,
                version
            })
            .await?;
            ride
        } else {
            create!(Ride {
                id,
                park_id,
                area_id,
                manufacturer_id,
                ride_model_id,
                relocated_from,
                name,
                category,
                min_height_cm,
                max_height_cm,
            })
            .await?
        };
        if category == Category::Coaster {
            RideCoaster::write(id, coaster).await?;
        }
        if let Some(names) = names {
            RideNameHistory::query()
                .filter(RideNameHistory::ride_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in names.into_iter().enumerate() {
                let (first_used_date, first_used_precision) =
                    entry.first_used.map(PartialDate::to_stored).unzip();
                create!(RideNameHistory {
                    ride_id: id,
                    position: position as i32,
                    name: entry.name,
                    first_used_date,
                    first_used_precision,
                })
                .await?;
            }
        }
        if let Some(statuses) = statuses {
            RideStatusHistory::query()
                .filter(RideStatusHistory::ride_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in statuses.into_iter().enumerate() {
                let (began_date, began_precision) = entry.began.map(PartialDate::to_stored).unzip();
                create!(RideStatusHistory {
                    ride_id: id,
                    position: position as i32,
                    status: entry.status,
                    began_date,
                    began_precision,
                })
                .await?;
            }
        }
        RecordType::Ride.record_change(id).await?;
        Ok(ride)
    }
}

async fn lock_row(id: Uuid) -> laravel::Result<Option<Ride>> {
    Ride::query()
        .filter(Ride::id.eq(id))
        .lock_for_update()
        .first()
        .await
}

async fn lock_manufacturer(id: Uuid) -> laravel::Result<Option<Manufacturer>> {
    Manufacturer::query()
        .filter(Manufacturer::id.eq(id))
        .shared_lock()
        .first()
        .await
}

const RELOCATION_SOURCE_ERROR: &str = "Choose an existing Ride at another Park that has not already relocated and is not a later Relocation of this Ride.";

// See ADR 0004.
async fn lock_relocation_source(
    ride: Uuid,
    park: Uuid,
    source: Uuid,
) -> laravel::Result<Option<NamedRef>> {
    if ride == source {
        return Ok(None);
    }
    let Some(record) = lock_row(source).await? else {
        return Ok(None);
    };
    if record.park_id == park {
        return Ok(None);
    }
    let mut visited = HashSet::from([ride, source]);
    let mut previous = record.relocated_from;
    while let Some(id) = previous {
        if !visited.insert(id) {
            return Ok(None);
        }
        let Some(ancestor) = lock_row(id).await? else {
            return Ok(None);
        };
        previous = ancestor.relocated_from;
    }
    if Ride::query()
        .filter(Ride::relocated_from.eq(source))
        .filter(Ride::id.ne(ride))
        .first()
        .await?
        .is_some()
    {
        return Ok(None);
    }
    Ok(Some(NamedRef {
        id: source,
        name: record.name,
    }))
}

pub(super) struct RideRevisionRecord;

struct LockedRide(Option<Ride>);

struct CurrentRide {
    ride: Ride,
    park_name: String,
    area_name: Option<String>,
    manufacturer_name: Option<String>,
    ride_model_name: Option<String>,
    details: RideDetails,
    relocations: RideRelocations,
}

// See ADR 0012.
impl RevisionRecord for RideRevisionRecord {
    fn label(&self) -> &'static str {
        "Ride"
    }

    fn key(&self) -> &'static str {
        "ride"
    }

    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription> {
        let changes = RideChanges::decode(revision)?;
        Ok(RevisionDescription {
            creation: changes.is_creation(),
            changes: serde_json::to_value(&changes)?,
            proposed_name: changes.name.and_then(|name| name.to),
        })
    }

    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>> {
        Box::pin(
            async move { Ok(Box::new(LockedRide(lock_row(id).await?)) as Box<dyn LockedRecord>) },
        )
    }

    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()> {
        Box::pin(async move {
            // See ADR 0004.
            if let Some(destination) = Ride::query()
                .filter(Ride::relocated_from.eq(id))
                .first()
                .await?
            {
                invalid!(revision => format!(
                    "{} still names this Ride as its Relocation source. Change or clear its Relocated from field first.",
                    destination.name
                ));
            }
            Ride::query().filter(Ride::id.eq(id)).delete().await?;
            Ok(())
        })
    }

    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>> {
        Box::pin(async move {
            Ok(Ride::query()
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
            let rides = Ride::query().find_many(ids).await?;
            let ride_ids = rides.iter().map(|ride| ride.id).collect();
            let park_ids: HashSet<_> = rides.iter().map(|ride| ride.park_id).collect();
            let area_ids: HashSet<_> = rides.iter().filter_map(|ride| ride.area_id).collect();
            let manufacturers = manufacturer_names(
                rides
                    .iter()
                    .filter_map(|ride| ride.manufacturer_id)
                    .collect(),
            )
            .await?;
            let ride_models =
                ride_model_names(rides.iter().filter_map(|ride| ride.ride_model_id).collect())
                    .await?;
            let mut details = RideDetails::load(ride_ids).await?;
            let mut relocations = load_relocations(&rides).await?;
            let parks: HashMap<_, _> = Park::query()
                .find_many(park_ids)
                .await?
                .into_iter()
                .map(|park| (park.id, park.name))
                .collect();
            let areas: HashMap<_, _> = Area::query()
                .find_many(area_ids)
                .await?
                .into_iter()
                .map(|area| (area.id, area.name))
                .collect();
            Ok(rides
                .into_iter()
                .map(|ride| {
                    let id = ride.id;
                    let park_name = parks.get(&ride.park_id).cloned().unwrap_or_default();
                    let area_name = ride
                        .area_id
                        .and_then(|area_id| areas.get(&area_id).cloned());
                    let details = details.remove(&id).unwrap_or_default();
                    let manufacturer_name = ride
                        .manufacturer_id
                        .and_then(|id| manufacturers.get(&id).cloned());
                    let ride_model_name = ride
                        .ride_model_id
                        .and_then(|id| ride_models.get(&id).cloned());
                    (
                        id,
                        Box::new(CurrentRide {
                            ride,
                            park_name,
                            area_name,
                            manufacturer_name,
                            ride_model_name,
                            details,
                            relocations: relocations.remove(&id).unwrap_or_default(),
                        }) as Box<dyn CurrentRecord>,
                    )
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
            &RideDetails::default(),
            since,
            Direction::Apply,
        )?
        .skipped)
    }
}

impl CurrentRecord for CurrentRide {
    fn name(&self) -> &str {
        &self.ride.name
    }

    fn resource(&self) -> laravel::Result<Value> {
        Ok(serde_json::to_value(RideResource::from_ride(
            &self.ride,
            &self.park_name,
            self.area_name.as_deref(),
            self.manufacturer_name.as_deref(),
            self.ride_model_name.as_deref(),
            &self.details,
            &self.relocations,
        ))?)
    }

    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>> {
        let direction = if revision.accepted_at.is_some() {
            Direction::Undo
        } else {
            Direction::Apply
        };
        Ok(plan_revision(revision, Some(&self.ride), &self.details, since, direction)?.skipped)
    }
}

impl LockedRecord for LockedRide {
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
            let details = if self.0.is_some() {
                read_details(id).await?
            } else {
                RideDetails::default()
            };
            let mut plan = plan_revision(revision, self.0.as_ref(), &details, since, direction)?;
            let target_park = plan
                .park
                .or_else(|| self.0.as_ref().map(|record| record.park_id));
            if let Some(Some(area)) = plan.area {
                let belongs = match target_park {
                    Some(park_id) => Area::query()
                        .filter(Area::id.eq(area))
                        .filter(Area::park_id.eq(park_id))
                        .shared_lock()
                        .first()
                        .await?
                        .is_some(),
                    None => false,
                };
                if !belongs {
                    if matches!(direction, Direction::Undo) {
                        plan.area = None;
                        plan.skipped.push("area".to_string());
                    } else {
                        invalid!(revision => "This Ride’s Area no longer belongs to its Park.");
                    }
                }
            }
            let before_manufacturer = self.0.as_ref().and_then(|record| record.manufacturer_id);
            let before_ride_model = self.0.as_ref().and_then(|record| record.ride_model_id);
            if let Some(id) = plan.ride_model.unwrap_or(before_ride_model) {
                let model = lock_reference(id).await?;
                let manufacturer = plan.manufacturer.unwrap_or(before_manufacturer);
                let valid = model
                    .as_ref()
                    .is_some_and(|record| manufacturer == Some(record.manufacturer_id));
                if !valid {
                    if direction == Direction::Undo {
                        if plan.ride_model.take().is_some() {
                            plan.skipped.push("ride_model".to_owned());
                        }
                        if let Some(proposed) = plan.manufacturer
                            && let Some(current_model) = before_ride_model
                            && !lock_reference(current_model)
                                .await?
                                .is_some_and(|record| proposed == Some(record.manufacturer_id))
                        {
                            plan.manufacturer = None;
                            plan.skipped.push("manufacturer".to_owned());
                        }
                    } else if model.is_some()
                        && plan.manufacturer.is_none()
                        && plan.ride_model == Some(Some(id))
                    {
                        plan.ride_model = None;
                        plan.skipped.push("ride_model".to_owned());
                    } else {
                        invalid!(ride_model => "Choose an existing Ride Model belonging to this Ride’s Manufacturer.");
                    }
                }
            }
            if let Some(Some(manufacturer)) = plan.manufacturer
                && lock_manufacturer(manufacturer).await?.is_none()
            {
                if direction == Direction::Undo {
                    plan.manufacturer = None;
                    plan.skipped.push("manufacturer".to_owned());
                } else {
                    invalid!(manufacturer => "Choose an existing Manufacturer.");
                }
            }
            if let Some(Some(source)) = plan.relocated_from {
                let park_id =
                    target_park.ok_or_else(|| laravel::Error::msg("A Ride needs a Park"))?;
                if lock_relocation_source(id, park_id, source).await?.is_none() {
                    if direction == Direction::Undo {
                        plan.relocated_from = None;
                        plan.skipped.push("relocated_from".to_owned());
                    } else {
                        invalid!(relocated_from => RELOCATION_SOURCE_ERROR);
                    }
                }
            }
            if plan.has_writes() {
                let name = plan
                    .name
                    .or_else(|| self.0.as_ref().map(|record| record.name.clone()))
                    .ok_or_else(|| laravel::Error::msg("A Ride needs a name"))?;
                let park_id =
                    target_park.ok_or_else(|| laravel::Error::msg("A Ride needs a Park"))?;
                let category = plan
                    .category
                    .or_else(|| self.0.as_ref().map(|record| record.category))
                    .ok_or_else(|| laravel::Error::msg("A Ride needs a Category"))?;
                let area_id = plan
                    .area
                    .unwrap_or_else(|| self.0.as_ref().and_then(|record| record.area_id));
                let manufacturer_id = plan.manufacturer.unwrap_or(before_manufacturer);
                let ride_model_id = plan.ride_model.unwrap_or(before_ride_model);
                let relocated_from = plan
                    .relocated_from
                    .unwrap_or_else(|| self.0.as_ref().and_then(|record| record.relocated_from));
                let min_height_cm = plan
                    .min_height_cm
                    .unwrap_or_else(|| self.0.as_ref().and_then(|record| record.min_height_cm));
                let max_height_cm = plan
                    .max_height_cm
                    .unwrap_or_else(|| self.0.as_ref().and_then(|record| record.max_height_cm));

                if self.0.is_none() {
                    let exists = Park::query()
                        .filter(Park::id.eq(park_id))
                        .shared_lock()
                        .first()
                        .await?
                        .is_some();
                    if !exists {
                        invalid!(revision => "This Ride’s Park no longer exists.");
                    }
                }
                Ride::write_revision(WriteRide {
                    id,
                    ride: self.0,
                    park_id,
                    area_id,
                    manufacturer_id,
                    ride_model_id,
                    relocated_from,
                    name,
                    category,
                    min_height_cm,
                    max_height_cm,
                    coaster: plan.coaster,
                    names: plan.names,
                    statuses: plan.statuses,
                })
                .await?;
            }
            Ok(plan.skipped)
        })
    }
}

struct RevisionPlan {
    name: Option<String>,
    park: Option<Uuid>,
    category: Option<Category>,
    area: Option<Option<Uuid>>,
    manufacturer: Option<Option<Uuid>>,
    ride_model: Option<Option<Uuid>>,
    relocated_from: Option<Option<Uuid>>,
    min_height_cm: Option<Option<i32>>,
    max_height_cm: Option<Option<i32>>,
    coaster: CoasterStats,
    coaster_changed: bool,
    names: Option<Vec<NameHistoryEntry>>,
    statuses: Option<Vec<StatusHistoryEntry>>,
    skipped: Vec<String>,
}

impl RevisionPlan {
    fn has_writes(&self) -> bool {
        self.name.is_some()
            || self.park.is_some()
            || self.category.is_some()
            || self.area.is_some()
            || self.manufacturer.is_some()
            || self.ride_model.is_some()
            || self.relocated_from.is_some()
            || self.min_height_cm.is_some()
            || self.max_height_cm.is_some()
            || self.coaster_changed
            || self.names.is_some()
            || self.statuses.is_some()
    }
}

fn plan_revision(
    revision: &Revision,
    ride: Option<&Ride>,
    before: &RideDetails,
    since: &[String],
    direction: Direction,
) -> laravel::Result<RevisionPlan> {
    let changes = RideChanges::decode(revision)?;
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
                ride.map(|record| &record.name),
            )
        })
        .flatten();
    let park = changes
        .park
        .as_ref()
        .and_then(|change| {
            let id_change = FieldChange {
                from: change.from.as_ref().map(|entry| entry.id),
                to: change.to.as_ref().map(|entry| entry.id),
            };
            value(
                eligible("park"),
                undo,
                &id_change,
                ride.map(|record| &record.park_id),
            )
        })
        .flatten();
    let category = changes
        .category
        .as_ref()
        .and_then(|change| {
            value(
                eligible("category"),
                undo,
                change,
                ride.map(|record| &record.category),
            )
        })
        .flatten();
    let area = changes.area.as_ref().and_then(|change| {
        let id_change = FieldChange {
            from: change.from.as_ref().map(|entry| entry.id),
            to: change.to.as_ref().map(|entry| entry.id),
        };
        value(
            eligible("area"),
            undo,
            &id_change,
            ride.and_then(|record| record.area_id.as_ref()),
        )
    });
    let manufacturer = changes.manufacturer.as_ref().and_then(|change| {
        let id_change = FieldChange {
            from: change.from.as_ref().map(|entry| entry.id),
            to: change.to.as_ref().map(|entry| entry.id),
        };
        value(
            eligible("manufacturer"),
            undo,
            &id_change,
            ride.and_then(|record| record.manufacturer_id.as_ref()),
        )
    });
    let ride_model = changes.ride_model.as_ref().and_then(|change| {
        let id_change = FieldChange {
            from: change.from.as_ref().map(|entry| entry.id),
            to: change.to.as_ref().map(|entry| entry.id),
        };
        value(
            eligible("ride_model"),
            undo,
            &id_change,
            ride.and_then(|record| record.ride_model_id.as_ref()),
        )
    });
    let relocated_from = changes.relocated_from.as_ref().and_then(|change| {
        let id_change = FieldChange {
            from: change.from.as_ref().map(|entry| entry.id),
            to: change.to.as_ref().map(|entry| entry.id),
        };
        value(
            eligible("relocated_from"),
            undo,
            &id_change,
            ride.and_then(|record| record.relocated_from.as_ref()),
        )
    });
    let mut min_height_cm = changes.min_height_cm.as_ref().and_then(|change| {
        value(
            eligible("min_height_cm"),
            undo,
            change,
            ride.and_then(|record| record.min_height_cm.as_ref()),
        )
    });
    let mut max_height_cm = changes.max_height_cm.as_ref().and_then(|change| {
        value(
            eligible("max_height_cm"),
            undo,
            change,
            ride.and_then(|record| record.max_height_cm.as_ref()),
        )
    });

    let next_min = min_height_cm.unwrap_or_else(|| ride.and_then(|record| record.min_height_cm));
    let next_max = max_height_cm.unwrap_or_else(|| ride.and_then(|record| record.max_height_cm));
    if let (Some(min), Some(max)) = (next_min, next_max)
        && min > max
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
                change.reverted_from(&before.names)
            } else {
                change.applied_to(&before.names)
            }
        });
    if (changes.name.is_some() && name.is_none())
        || (changes.name_history.is_some() && names.is_none())
    {
        name = None;
        names = None;
    }

    let statuses = changes
        .status_history
        .as_ref()
        .filter(|_| eligible("status_history"))
        .and_then(|change| {
            if undo {
                change.reverted_from(&before.statuses)
            } else {
                change.applied_to(&before.statuses)
            }
        });

    let target_category = category.or_else(|| ride.map(|record| record.category));
    let (coaster, coaster_skipped) = changes.coaster.plan(
        before.coaster,
        target_category == Some(Category::Coaster),
        undo,
        eligible,
        was_skipped,
    );
    let skipped = [
        ("name", changes.name.is_some(), name.is_some()),
        ("park", changes.park.is_some(), park.is_some()),
        ("category", changes.category.is_some(), category.is_some()),
        ("area", changes.area.is_some(), area.is_some()),
        (
            "manufacturer",
            changes.manufacturer.is_some(),
            manufacturer.is_some(),
        ),
        (
            "ride_model",
            changes.ride_model.is_some(),
            ride_model.is_some(),
        ),
        (
            "min_height_cm",
            changes.min_height_cm.is_some(),
            min_height_cm.is_some(),
        ),
        (
            "relocated_from",
            changes.relocated_from.is_some(),
            relocated_from.is_some(),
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
        (
            "status_history",
            changes.status_history.is_some(),
            statuses.is_some(),
        ),
    ]
    .into_iter()
    .filter(|(field, changed, applied)| *changed && !applied && !was_skipped(field))
    .map(|(field, _, _)| field.to_owned())
    .chain(coaster_skipped)
    .collect();

    Ok(RevisionPlan {
        name,
        park,
        category,
        area,
        manufacturer,
        ride_model,
        relocated_from,
        min_height_cm,
        max_height_cm,
        coaster,
        coaster_changed: coaster != before.coaster,
        names,
        statuses,
        skipped,
    })
}
