//! Manufacturer and Name History models. See ADR 0024.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::http::resources::manufacturer::ManufacturerResource;
use crate::models::{Country, DatePrecision, PartialDate, Ride, RideModel, User};

use super::revision::{
    CurrentRecord, Direction, FieldChange, HistoryChange, LockedRecord, NameHistoryChange,
    NameHistoryEntry, RecordQuery, RecordType, Revision, RevisionDescription, RevisionRecord,
};

#[model]
pub struct Manufacturer {
    pub id: Uuid,
    pub name: String,
    pub country: Option<String>,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ManufacturerNameHistory {
    pub id: i64,
    pub manufacturer_id: Uuid,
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
        for entry in ManufacturerNameHistory::query()
            .filter(ManufacturerNameHistory::manufacturer_id.is_in(ids))
            .order_by(ManufacturerNameHistory::position)
            .get()
            .await?
        {
            names
                .entry(entry.manufacturer_id)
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

#[derive(Deserialize, Serialize)]
struct ManufacturerChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    country: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_history: Option<NameHistoryChange>,
}

impl ManufacturerChanges {
    const SCHEMA_VERSION: i32 = 1;

    fn decode(revision: &Revision) -> laravel::Result<Self> {
        if revision.schema_version != Self::SCHEMA_VERSION {
            return Err(laravel::abort_with(
                409,
                format!(
                    "Unsupported Manufacturer Revision schema version {}",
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

pub enum ManufacturerSave {
    Create {
        names: Vec<NameHistoryEntry>,
        country: Option<Country>,
    },
    Rename(NameHistoryEntry),
    CorrectName(NameHistoryEntry),
    NameHistory(Vec<NameHistoryEntry>),
    Country(Option<Country>),
}

pub enum ManufacturerSaveResult {
    Saved(Manufacturer),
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
}

impl Manufacturer {
    // See ADR 0012 and ADR 0024.
    pub async fn save_revision(
        target: Option<(Uuid, i64)>,
        contributor_id: i64,
        edit: ManufacturerSave,
    ) -> laravel::Result<ManufacturerSaveResult> {
        use ManufacturerSaveResult::*;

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
            let manufacturer = if let Some((id, version)) = target {
                let Some(manufacturer) = lock_row(id).await? else {
                    return Ok(NotFound);
                };
                if manufacturer.version != version {
                    return Ok(Stale);
                }
                Some(manufacturer)
            } else {
                None
            };
            let id = manufacturer
                .as_ref()
                .map_or_else(laravel::str::uuid7, |record| record.id);
            let before_names = if manufacturer.is_some() {
                read_names(id).await?
            } else {
                Vec::new()
            };
            let before_name = manufacturer.as_ref().map(|record| &record.name);
            let before_country = manufacturer
                .as_ref()
                .and_then(|record| record.country.clone());
            let (names, country) = match (edit, manufacturer.is_some()) {
                (ManufacturerSave::Create { names, country }, false) => {
                    (names, country.map(|code| code.to_string()))
                }
                (ManufacturerSave::Rename(entry), true) => {
                    let mut names = before_names.clone();
                    names.push(entry);
                    (names, before_country.clone())
                }
                (ManufacturerSave::CorrectName(entry), true) => {
                    let mut names = before_names.clone();
                    let Some(last) = names.last_mut() else {
                        return Ok(EmptyNameHistory);
                    };
                    *last = entry;
                    (names, before_country.clone())
                }
                (ManufacturerSave::NameHistory(names), true) => (names, before_country.clone()),
                (ManufacturerSave::Country(country), true) => {
                    (before_names.clone(), country.map(|code| code.to_string()))
                }
                _ => return Ok(UnsupportedEdit),
            };
            let Some(last) = names.last() else {
                return Ok(EmptyNameHistory);
            };
            if let Some(index) = names.iter().position(|entry| entry.name.trim().is_empty()) {
                return Ok(BlankName(index));
            }
            let name = last.name.clone();
            let changes = ManufacturerChanges {
                name: FieldChange::between(before_name, &name),
                country: (before_country != country).then(|| FieldChange {
                    from: before_country,
                    to: country.clone(),
                }),
                name_history: HistoryChange::between(&before_names, &names),
            };
            if changes.name.is_none() && changes.country.is_none() && changes.name_history.is_none()
            {
                return Ok(Unchanged);
            }
            let history = changes.name_history.is_some().then_some(names);
            create!(Revision {
                id: laravel::str::uuid7(),
                record_type: RecordType::Manufacturer,
                record_id: id,
                contributor_id,
                changes: Json(Map::deserialize(serde_json::to_value(changes)?)?),
                schema_version: ManufacturerChanges::SCHEMA_VERSION,
                accepted_at: (!pending).then(laravel::now),
            })
            .await?;
            if pending {
                return Ok(Pending);
            }
            Ok(Saved(
                Self::write_revision(id, manufacturer, name, country, history).await?,
            ))
        })
        .await
    }

    async fn write_revision(
        id: Uuid,
        manufacturer: Option<Self>,
        name: String,
        country: Option<String>,
        names: Option<Vec<NameHistoryEntry>>,
    ) -> laravel::Result<Self> {
        let manufacturer = if let Some(mut manufacturer) = manufacturer {
            let version = manufacturer.version + 1;
            update!(manufacturer {
                name,
                country,
                version
            })
            .await?;
            manufacturer
        } else {
            create!(Manufacturer { id, name, country }).await?
        };
        if let Some(names) = names {
            ManufacturerNameHistory::query()
                .filter(ManufacturerNameHistory::manufacturer_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in names.into_iter().enumerate() {
                let (first_used_date, first_used_precision) =
                    entry.first_used.map(PartialDate::to_stored).unzip();
                create!(ManufacturerNameHistory {
                    manufacturer_id: id,
                    position: position as i32,
                    name: entry.name,
                    first_used_date,
                    first_used_precision,
                })
                .await?;
            }
        }
        RecordType::Manufacturer.record_change(id).await?;
        Ok(manufacturer)
    }
}

async fn lock_row(id: Uuid) -> laravel::Result<Option<Manufacturer>> {
    Manufacturer::query()
        .filter(Manufacturer::id.eq(id))
        .lock_for_update()
        .first()
        .await
}

pub(super) struct ManufacturerRevisionRecord;

struct LockedManufacturer(Option<Manufacturer>);

struct CurrentManufacturer {
    manufacturer: Manufacturer,
    names: Vec<NameHistoryEntry>,
}

// See ADR 0012.
impl RevisionRecord for ManufacturerRevisionRecord {
    fn label(&self) -> &'static str {
        "Manufacturer"
    }

    fn key(&self) -> &'static str {
        "manufacturer"
    }

    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription> {
        let changes = ManufacturerChanges::decode(revision)?;
        Ok(RevisionDescription {
            creation: changes.is_creation(),
            changes: serde_json::to_value(&changes)?,
            proposed_name: changes.name.and_then(|name| name.to),
        })
    }

    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>> {
        Box::pin(async move {
            Ok(Box::new(LockedManufacturer(lock_row(id).await?)) as Box<dyn LockedRecord>)
        })
    }

    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()> {
        Box::pin(async move {
            let ride_models = RideModel::query()
                .filter(RideModel::manufacturer_id.eq(id))
                .order_by(RideModel::name)
                .order_by(RideModel::id)
                .get()
                .await?;
            let rides = Ride::query()
                .filter(Ride::manufacturer_id.eq(id))
                .order_by(Ride::name)
                .order_by(Ride::id)
                .get()
                .await?;
            if !ride_models.is_empty() {
                let names = ride_models
                    .iter()
                    .map(|record| record.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let rides = rides
                    .iter()
                    .map(|record| record.name.as_str())
                    .collect::<Vec<_>>();
                let rides_message = if rides.is_empty() {
                    String::new()
                } else {
                    format!(
                        " These Rides still name this Manufacturer: {}.",
                        rides.join(", ")
                    )
                };
                laravel::validation::invalid!(
                    revision => format!(
                        "These Ride Models still belong to this Manufacturer: {names}.{rides_message}"
                    )
                );
            }
            if !rides.is_empty() {
                let names = rides
                    .iter()
                    .map(|ride| ride.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                laravel::validation::invalid!(
                    revision => format!(
                        "These Rides still name this Manufacturer: {names}. Change or clear their Manufacturer first."
                    )
                );
            }
            Manufacturer::query()
                .filter(Manufacturer::id.eq(id))
                .delete()
                .await?;
            Ok(())
        })
    }

    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>> {
        Box::pin(async move {
            Ok(Manufacturer::query()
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
            let records = Manufacturer::query().find_many(ids).await?;
            let mut names = load_names(records.iter().map(|record| record.id).collect()).await?;
            Ok(records
                .into_iter()
                .map(|manufacturer| {
                    let id = manufacturer.id;
                    let names = names.remove(&id).unwrap_or_default();
                    (
                        id,
                        Box::new(CurrentManufacturer {
                            manufacturer,
                            names,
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
        Ok(plan_revision(revision, None, &[], since, Direction::Apply)?.skipped)
    }
}

impl CurrentRecord for CurrentManufacturer {
    fn name(&self) -> &str {
        &self.manufacturer.name
    }

    fn resource(&self) -> laravel::Result<Value> {
        Ok(serde_json::to_value(
            ManufacturerResource::from_manufacturer(&self.manufacturer, &self.names),
        )?)
    }

    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>> {
        Ok(plan_revision(
            revision,
            Some(&self.manufacturer),
            &self.names,
            since,
            Direction::Apply,
        )?
        .skipped)
    }
}

impl LockedRecord for LockedManufacturer {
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
            let plan = plan_revision(revision, self.0.as_ref(), &names, since, direction)?;
            if plan.name.is_some() || plan.country.is_some() || plan.names.is_some() {
                let name = plan
                    .name
                    .or_else(|| self.0.as_ref().map(|record| record.name.clone()))
                    .ok_or_else(|| laravel::Error::msg("A Manufacturer needs a name"))?;
                let country = plan
                    .country
                    .unwrap_or_else(|| self.0.as_ref().and_then(|record| record.country.clone()));
                Manufacturer::write_revision(id, self.0, name, country, plan.names).await?;
            }
            Ok(plan.skipped)
        })
    }
}

struct RevisionPlan {
    name: Option<String>,
    country: Option<Option<String>>,
    names: Option<Vec<NameHistoryEntry>>,
    skipped: Vec<String>,
}

fn plan_revision(
    revision: &Revision,
    manufacturer: Option<&Manufacturer>,
    before_names: &[NameHistoryEntry],
    since: &[String],
    direction: Direction,
) -> laravel::Result<RevisionPlan> {
    let changes = ManufacturerChanges::decode(revision)?;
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
    let value = |field: &str, change: &FieldChange<String>, current: Option<&String>| {
        let (from, to) = if undo {
            (&change.to, &change.from)
        } else {
            (&change.from, &change.to)
        };
        (eligible(field) && current == from.as_ref()).then(|| to.clone())
    };
    let mut name = changes
        .name
        .as_ref()
        .and_then(|change| value("name", change, manufacturer.map(|record| &record.name)))
        .flatten();
    let country = changes.country.as_ref().and_then(|change| {
        value(
            "country",
            change,
            manufacturer.and_then(|record| record.country.as_ref()),
        )
    });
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
    let skipped = [
        ("name", changes.name.is_some(), name.is_some()),
        ("country", changes.country.is_some(), country.is_some()),
        (
            "name_history",
            changes.name_history.is_some(),
            names.is_some(),
        ),
    ]
    .into_iter()
    .filter(|(field, changed, applied)| *changed && !applied && !was_skipped(field))
    .map(|(field, _, _)| field.to_owned())
    .collect();
    Ok(RevisionPlan {
        name,
        country,
        names,
        skipped,
    })
}
