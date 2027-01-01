//! Ride, Category, Name History and Status History models. See ADR 0004, ADR 0005 and ADR 0024.

use std::collections::{HashMap, HashSet};

use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http::resources::manufacturer::manufacturer_names;
use crate::http::resources::placed::seasonal_occurrences;
use crate::http::resources::ride::{RideResource, load_relocations};
use crate::http::resources::ride_model::ride_model_names;
use crate::models::Manufacturer;

use super::coaster::{CoasterChanges, CoasterStats, RideCoaster};
use super::placed::{
    Core, Eligibility, Fields, Histories, Kind, KindChanges, KindPlan, NamedRef, Outcome, Placed,
    PlacedChanges, Placement, Placements, Refusal, Save, SaveResult, placed_record,
};
use super::revision::{Direction, FieldChange, RecordType, planned, planned_ref};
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

placed_record!(Ride, ride_id, RideNameHistory, RideStatusHistory);

#[derive(Default)]
pub(crate) struct RideDetails {
    pub histories: Histories,
    pub coaster: CoasterStats,
}

impl AsRef<Histories> for RideDetails {
    fn as_ref(&self) -> &Histories {
        &self.histories
    }
}

impl From<Histories> for RideDetails {
    fn from(histories: Histories) -> Self {
        Self {
            histories,
            coaster: CoasterStats::default(),
        }
    }
}

impl RideDetails {
    pub(crate) async fn with_coasters(
        histories: HashMap<Uuid, Histories>,
        ids: Vec<Uuid>,
    ) -> laravel::Result<HashMap<Uuid, Self>> {
        let mut details: HashMap<Uuid, Self> = histories
            .into_iter()
            .map(|(id, histories)| (id, histories.into()))
            .collect();
        for (id, coaster) in RideCoaster::load_stats(ids).await? {
            details.entry(id).or_default().coaster = coaster;
        }
        Ok(details)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub(crate) struct RideChanges {
    #[serde(flatten)]
    placed: PlacedChanges,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<FieldChange<Category>>,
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
}

impl From<PlacedChanges> for RideChanges {
    fn from(placed: PlacedChanges) -> Self {
        Self {
            placed,
            category: None,
            manufacturer: None,
            ride_model: None,
            relocated_from: None,
            min_height_cm: None,
            max_height_cm: None,
            coaster: CoasterChanges::default(),
        }
    }
}

impl KindChanges for RideChanges {
    fn placed(&self) -> &PlacedChanges {
        &self.placed
    }

    fn is_empty(&self) -> bool {
        self.placed.is_empty()
            && self.category.is_none()
            && self.manufacturer.is_none()
            && self.ride_model.is_none()
            && self.relocated_from.is_none()
            && self.min_height_cm.is_none()
            && self.max_height_cm.is_none()
            && self.coaster.is_empty()
    }
}

pub(crate) type RideSave = Save<NewRide, RideDetailsChange>;
pub(crate) type RideSaveResult = SaveResult<Ride, RideRefusal>;

impl Ride {
    pub(crate) async fn save_as_system(
        target: Option<Uuid>,
        edit: RideSave,
    ) -> laravel::Result<RideSaveResult> {
        super::placed::save_as_system(target, edit).await
    }
}

pub(crate) struct NewRide {
    pub manufacturer_id: Option<Uuid>,
    pub ride_model_id: Option<Uuid>,
    pub relocated_from: Option<Uuid>,
    pub category: Category,
    pub min_height_cm: Option<i32>,
    pub max_height_cm: Option<i32>,
    pub coaster: Option<CoasterStats>,
}

pub(crate) struct RideDetailsChange {
    pub category: Option<Category>,
    pub manufacturer_id: Option<Option<Uuid>>,
    pub ride_model_id: Option<Option<Uuid>>,
    pub relocated_from: Option<Option<Uuid>>,
    pub min_height_cm: Option<Option<i32>>,
    pub max_height_cm: Option<Option<i32>>,
    pub coaster: Option<CoasterStats>,
}

pub(crate) enum RideRefusal {
    UnknownManufacturer,
    UnknownRideModel,
    RideModelManufacturerMismatch,
    CategoryImmutable,
    InvalidMinHeight,
    InvalidMaxHeight,
    HeightRangeInverted,
}

#[derive(Default)]
pub(crate) struct RideWrite {
    manufacturer_id: Option<Uuid>,
    ride_model_id: Option<Uuid>,
    relocated_from: Option<Uuid>,
    category: Option<Category>,
    min_height_cm: Option<i32>,
    max_height_cm: Option<i32>,
    coaster: CoasterStats,
    coaster_input: Option<CoasterStats>,
}

#[derive(Default)]
pub(crate) struct RidePlan {
    category: Option<Category>,
    manufacturer: Option<Option<Uuid>>,
    ride_model: Option<Option<Uuid>>,
    relocated_from: Option<Option<Uuid>>,
    min_height_cm: Option<Option<i32>>,
    max_height_cm: Option<Option<i32>>,
    coaster: CoasterStats,
    coaster_changed: bool,
}

fn optional_change<T: Eq + Clone>(from: Option<T>, to: Option<T>) -> Option<FieldChange<T>> {
    (from != to).then_some(FieldChange { from, to })
}

// See ADR 0004.
impl Kind for Ride {
    const RECORD_TYPE: RecordType = RecordType::Ride;
    const LABEL: &'static str = "Ride";
    const KEY: &'static str = "ride";

    type Changes = RideChanges;
    type Before = RideDetails;
    type New = NewRide;
    type Change = RideDetailsChange;
    type Write = RideWrite;
    type Plan = RidePlan;
    type Refusal = RideRefusal;

    async fn write(ride: Option<Self>, core: Core, write: RideWrite) -> laravel::Result<Self> {
        let Core {
            id,
            owner,
            area_id,
            name,
        } = core;
        let park_id = owner.id;
        let RideWrite {
            manufacturer_id,
            ride_model_id,
            relocated_from,
            category,
            min_height_cm,
            max_height_cm,
            coaster,
            ..
        } = write;
        let category = category.ok_or_else(|| laravel::Error::msg("A Ride needs a Category"))?;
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
        Ok(ride)
    }

    async fn current(rides: Vec<Self>) -> laravel::Result<Vec<(Self, RideDetails, Value)>> {
        let ride_ids = rides.iter().map(|ride| ride.id).collect();
        let manufacturers = manufacturer_names(
            rides
                .iter()
                .filter_map(|ride| ride.manufacturer_id)
                .collect(),
        )
        .await?;
        let ride_models =
            ride_model_names(rides.iter().filter_map(|ride| ride.ride_model_id).collect()).await?;
        let Placements {
            histories,
            parks,
            areas,
            memberships,
            ..
        } = Placements::load(&rides).await?;
        let mut details = RideDetails::with_coasters(histories, ride_ids).await?;
        let mut relocations = load_relocations(&rides).await?;
        rides
            .into_iter()
            .map(|ride| {
                let park_name = parks.get(&ride.park_id).map_or("", String::as_str);
                let area_name = ride
                    .area_id
                    .and_then(|area_id| areas.get(&area_id).map(String::as_str));
                let details = details.remove(&ride.id).unwrap_or_default();
                let view = serde_json::to_value(RideResource::from_ride(
                    &ride,
                    park_name,
                    area_name,
                    ride.manufacturer_id
                        .and_then(|id| manufacturers.get(&id).map(String::as_str)),
                    ride.ride_model_id
                        .and_then(|id| ride_models.get(&id).map(String::as_str)),
                    &details,
                    &relocations.remove(&ride.id).unwrap_or_default(),
                    seasonal_occurrences(memberships.get(&ride.id)),
                ))?;
                Ok((ride, details, view))
            })
            .collect()
    }

    async fn load_before(id: Uuid) -> laravel::Result<RideDetails> {
        let histories = Ride::load_histories(vec![id]).await?;
        Ok(RideDetails::with_coasters(histories, vec![id])
            .await?
            .remove(&id)
            .unwrap_or_default())
    }

    fn prepare(
        record: Option<&Self>,
        fields: Fields<NewRide, RideDetailsChange>,
    ) -> Result<RideWrite, RideRefusal> {
        let mut write = RideWrite {
            manufacturer_id: record.and_then(|record| record.manufacturer_id),
            ride_model_id: record.and_then(|record| record.ride_model_id),
            relocated_from: record.and_then(|record| record.relocated_from),
            category: record.map(|record| record.category),
            min_height_cm: record.and_then(|record| record.min_height_cm),
            max_height_cm: record.and_then(|record| record.max_height_cm),
            ..RideWrite::default()
        };
        match fields {
            Fields::New(new) => {
                write.manufacturer_id = new.manufacturer_id;
                write.ride_model_id = new.ride_model_id;
                write.relocated_from = new.relocated_from;
                write.category = Some(new.category);
                write.min_height_cm = new.min_height_cm;
                write.max_height_cm = new.max_height_cm;
                write.coaster_input = new.coaster;
            }
            Fields::Unchanged => {}
            Fields::Changed(change) => {
                if change.category.is_some() && change.category != write.category {
                    return Err(RideRefusal::CategoryImmutable);
                }
                write.manufacturer_id = change.manufacturer_id.unwrap_or(write.manufacturer_id);
                write.ride_model_id = change.ride_model_id.unwrap_or(write.ride_model_id);
                write.relocated_from = change.relocated_from.unwrap_or(write.relocated_from);
                write.min_height_cm = change.min_height_cm.unwrap_or(write.min_height_cm);
                write.max_height_cm = change.max_height_cm.unwrap_or(write.max_height_cm);
                write.coaster_input = change.coaster;
            }
        }
        Ok(write)
    }

    fn validate(
        write: &mut RideWrite,
        placement: &Placement,
        before: &RideDetails,
    ) -> laravel::Result<Result<(), Refusal<RideRefusal>>> {
        // See ADR 0005.
        if write.coaster_input.is_some() && write.category != Some(Category::Coaster) {
            invalid!(coaster => "Coaster stats can only be recorded for a Roller Coaster.");
        }
        write.coaster = write.coaster_input.unwrap_or(before.coaster).validate()?;
        if let Err(refusal) = placement.check_names() {
            return Ok(Err(Refusal::Placed(refusal)));
        }
        let (min, max) = (write.min_height_cm, write.max_height_cm);
        if min.is_some_and(|height| height <= 0) {
            return Ok(Err(Refusal::Kind(RideRefusal::InvalidMinHeight)));
        }
        if max.is_some_and(|height| height <= 0) {
            return Ok(Err(Refusal::Kind(RideRefusal::InvalidMaxHeight)));
        }
        if let (Some(min), Some(max)) = (min, max)
            && min > max
        {
            return Ok(Err(Refusal::Kind(RideRefusal::HeightRangeInverted)));
        }
        Ok(Ok(()))
    }

    async fn add_changes(
        changes: &mut RideChanges,
        id: Uuid,
        owner: super::placed::Owner,
        record: Option<&Self>,
        before: &RideDetails,
        write: &mut RideWrite,
    ) -> laravel::Result<Result<(), RideRefusal>> {
        use RideRefusal::*;

        let park_id = owner.id;
        let before_manufacturer = record.and_then(|record| record.manufacturer_id);
        let before_ride_model = record.and_then(|record| record.ride_model_id);
        let before_relocated_from = record.and_then(|record| record.relocated_from);
        let mut manufacturer_id = write.manufacturer_id;
        let ride_model_id = write.ride_model_id;
        let relocated_from = write.relocated_from;
        // See ADR 0006.
        let ride_model_record = if let Some(id) = ride_model_id {
            let Some(record) = lock_reference(id).await? else {
                return Ok(Err(UnknownRideModel));
            };
            if manufacturer_id.is_some_and(|id| id != record.manufacturer_id) {
                return Ok(Err(RideModelManufacturerMismatch));
            }
            manufacturer_id = Some(record.manufacturer_id);
            Some(record)
        } else {
            None
        };
        changes.ride_model = if before_ride_model != ride_model_id {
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
        changes.manufacturer = if before_manufacturer != manufacturer_id {
            let to = if let Some(id) = manufacturer_id {
                let Some(record) = lock_manufacturer(id).await? else {
                    return Ok(Err(UnknownManufacturer));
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
        changes.relocated_from = if before_relocated_from != relocated_from {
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
        write.manufacturer_id = manufacturer_id;
        changes.category = write.category.and_then(|category| {
            FieldChange::between(record.map(|record| &record.category), &category)
        });
        changes.min_height_cm = optional_change(
            record.and_then(|record| record.min_height_cm),
            write.min_height_cm,
        );
        changes.max_height_cm = optional_change(
            record.and_then(|record| record.max_height_cm),
            write.max_height_cm,
        );
        changes.coaster = CoasterChanges::between(before.coaster, write.coaster);
        Ok(Ok(()))
    }

    fn plan(
        changes: &RideChanges,
        record: Option<&Self>,
        before: &RideDetails,
        eligibility: &Eligibility<'_>,
        shared: [Outcome; 5],
    ) -> KindPlan<RidePlan> {
        let undo = eligibility.direction == Direction::Undo;
        let eligible = |field: &str| eligibility.eligible(field);
        let category = changes
            .category
            .as_ref()
            .and_then(|change| {
                planned(
                    eligible("category"),
                    undo,
                    change,
                    record.map(|record| &record.category),
                )
            })
            .flatten();
        let manufacturer = planned_ref(
            eligible("manufacturer"),
            undo,
            changes.manufacturer.as_ref(),
            record.and_then(|record| record.manufacturer_id.as_ref()),
            |entry| entry.id,
        );
        let ride_model = planned_ref(
            eligible("ride_model"),
            undo,
            changes.ride_model.as_ref(),
            record.and_then(|record| record.ride_model_id.as_ref()),
            |entry| entry.id,
        );
        let relocated_from = planned_ref(
            eligible("relocated_from"),
            undo,
            changes.relocated_from.as_ref(),
            record.and_then(|record| record.relocated_from.as_ref()),
            |entry| entry.id,
        );
        let mut min_height_cm = changes.min_height_cm.as_ref().and_then(|change| {
            planned(
                eligible("min_height_cm"),
                undo,
                change,
                record.and_then(|record| record.min_height_cm.as_ref()),
            )
        });
        let mut max_height_cm = changes.max_height_cm.as_ref().and_then(|change| {
            planned(
                eligible("max_height_cm"),
                undo,
                change,
                record.and_then(|record| record.max_height_cm.as_ref()),
            )
        });

        let next_min =
            min_height_cm.unwrap_or_else(|| record.and_then(|record| record.min_height_cm));
        let next_max =
            max_height_cm.unwrap_or_else(|| record.and_then(|record| record.max_height_cm));
        if let (Some(min), Some(max)) = (next_min, next_max)
            && min > max
        {
            min_height_cm = None;
            max_height_cm = None;
        }

        let target_category = category.or_else(|| record.map(|record| record.category));
        let (coaster, coaster_skipped) = changes.coaster.plan(
            before.coaster,
            target_category == Some(Category::Coaster),
            undo,
            eligible,
            |field| eligibility.was_skipped(field),
        );
        let [name, park, area, name_history, status_history] = shared;
        let outcomes = vec![
            name,
            park,
            ("category", changes.category.is_some(), category.is_some()),
            area,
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
            name_history,
            status_history,
        ];
        KindPlan {
            own: RidePlan {
                category,
                manufacturer,
                ride_model,
                relocated_from,
                min_height_cm,
                max_height_cm,
                coaster,
                coaster_changed: coaster != before.coaster,
            },
            outcomes,
            skipped: coaster_skipped,
        }
    }

    async fn check_plan(
        plan: &mut RidePlan,
        id: Uuid,
        park_id: Option<Uuid>,
        record: Option<&Self>,
        direction: Direction,
        skipped: &mut Vec<String>,
    ) -> laravel::Result<()> {
        let before_manufacturer = record.and_then(|record| record.manufacturer_id);
        let before_ride_model = record.and_then(|record| record.ride_model_id);
        if let Some(id) = plan.ride_model.unwrap_or(before_ride_model) {
            let model = lock_reference(id).await?;
            let manufacturer = plan.manufacturer.unwrap_or(before_manufacturer);
            let valid = model
                .as_ref()
                .is_some_and(|record| manufacturer == Some(record.manufacturer_id));
            if !valid {
                if direction == Direction::Undo {
                    if plan.ride_model.take().is_some() {
                        skipped.push("ride_model".to_owned());
                    }
                    if let Some(proposed) = plan.manufacturer
                        && let Some(current_model) = before_ride_model
                        && !lock_reference(current_model)
                            .await?
                            .is_some_and(|record| proposed == Some(record.manufacturer_id))
                    {
                        plan.manufacturer = None;
                        skipped.push("manufacturer".to_owned());
                    }
                } else if model.is_some()
                    && plan.manufacturer.is_none()
                    && plan.ride_model == Some(Some(id))
                {
                    plan.ride_model = None;
                    skipped.push("ride_model".to_owned());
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
                skipped.push("manufacturer".to_owned());
            } else {
                invalid!(manufacturer => "Choose an existing Manufacturer.");
            }
        }
        if let Some(Some(source)) = plan.relocated_from {
            let park_id = park_id.ok_or_else(|| laravel::Error::msg("A Ride needs a Park"))?;
            if lock_relocation_source(id, park_id, source).await?.is_none() {
                if direction == Direction::Undo {
                    plan.relocated_from = None;
                    skipped.push("relocated_from".to_owned());
                } else {
                    invalid!(relocated_from => RELOCATION_SOURCE_ERROR);
                }
            }
        }
        Ok(())
    }

    fn has_own_writes(plan: &RidePlan) -> bool {
        plan.category.is_some()
            || plan.manufacturer.is_some()
            || plan.ride_model.is_some()
            || plan.relocated_from.is_some()
            || plan.min_height_cm.is_some()
            || plan.max_height_cm.is_some()
            || plan.coaster_changed
    }

    fn resolve(
        plan: RidePlan,
        record: Option<&Self>,
        _before: &RideDetails,
    ) -> laravel::Result<RideWrite> {
        Ok(RideWrite {
            manufacturer_id: plan
                .manufacturer
                .unwrap_or_else(|| record.and_then(|record| record.manufacturer_id)),
            ride_model_id: plan
                .ride_model
                .unwrap_or_else(|| record.and_then(|record| record.ride_model_id)),
            relocated_from: plan
                .relocated_from
                .unwrap_or_else(|| record.and_then(|record| record.relocated_from)),
            category: plan
                .category
                .or_else(|| record.map(|record| record.category)),
            min_height_cm: plan
                .min_height_cm
                .unwrap_or_else(|| record.and_then(|record| record.min_height_cm)),
            max_height_cm: plan
                .max_height_cm
                .unwrap_or_else(|| record.and_then(|record| record.max_height_cm)),
            coaster: plan.coaster,
            coaster_input: None,
        })
    }

    async fn check_remove(id: Uuid) -> laravel::Result<()> {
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
        Ok(())
    }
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
    let Some(record) = Ride::lock_row(source).await? else {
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
        let Some(ancestor) = Ride::lock_row(id).await? else {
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
