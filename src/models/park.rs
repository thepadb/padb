//! Park, Area, Status History and Name History models. See ADR 0024.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::models::revision::{
    AreaChange, AreasChange, Change, FieldChange, HistoryChange, NameHistoryEntry, ParkChanges,
    RecordType, RevisedArea, Revision, StatusHistoryEntry,
};
use crate::models::{Country, DatePrecision, PartialDate, User};

/// A Park's operating status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParkStatus {
    Announced,
    UnderConstruction,
    Operating,
    Refurbishing,
    Sbno,
    Closed,
    Demolished,
    Relocated,
}

#[model]
pub struct Park {
    pub id: Uuid,
    pub name: String,
    pub country: String,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Area {
    pub id: Uuid,
    pub park_id: Uuid,
    pub name: String,
}

#[model]
pub struct ParkStatusHistory {
    pub id: i64,
    pub park_id: Uuid,
    pub position: i32,
    pub status: ParkStatus,
    pub began_date: Option<Date>,
    pub began_precision: Option<DatePrecision>,
}

#[model]
pub struct ParkNameHistory {
    pub id: i64,
    pub park_id: Uuid,
    pub position: i32,
    pub name: String,
    pub first_used_date: Option<Date>,
    pub first_used_precision: Option<DatePrecision>,
}

impl From<ParkNameHistory> for NameHistoryEntry {
    fn from(entry: ParkNameHistory) -> Self {
        Self {
            name: entry.name,
            first_used: PartialDate::read_stored(entry.first_used_date, entry.first_used_precision),
        }
    }
}

impl From<ParkStatusHistory> for StatusHistoryEntry {
    fn from(entry: ParkStatusHistory) -> Self {
        Self {
            status: entry.status,
            began: PartialDate::read_stored(entry.began_date, entry.began_precision),
        }
    }
}

#[derive(Default)]
pub(crate) struct ParkDetails {
    pub areas: Vec<Area>,
    pub names: Vec<NameHistoryEntry>,
    pub statuses: Vec<StatusHistoryEntry>,
}

impl ParkDetails {
    pub async fn load(ids: Vec<Uuid>) -> laravel::Result<HashMap<Uuid, Self>> {
        let mut details: HashMap<Uuid, Self> = HashMap::new();
        if ids.is_empty() {
            return Ok(details);
        }
        for area in Area::query()
            .filter(Area::park_id.is_in(ids.clone()))
            .order_by(Area::name)
            .order_by(Area::id)
            .get()
            .await?
        {
            details.entry(area.park_id).or_default().areas.push(area);
        }
        for entry in ParkNameHistory::query()
            .filter(ParkNameHistory::park_id.is_in(ids.clone()))
            .order_by(ParkNameHistory::position)
            .get()
            .await?
        {
            details
                .entry(entry.park_id)
                .or_default()
                .names
                .push(entry.into());
        }
        for entry in ParkStatusHistory::query()
            .filter(ParkStatusHistory::park_id.is_in(ids))
            .order_by(ParkStatusHistory::position)
            .get()
            .await?
        {
            details
                .entry(entry.park_id)
                .or_default()
                .statuses
                .push(entry.into());
        }
        Ok(details)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaSave {
    pub id: Option<Uuid>,
    pub name: String,
}

#[derive(Default)]
pub struct ParkSections {
    pub country: Option<Country>,
    pub names: Option<Vec<NameHistoryEntry>>,
    pub statuses: Option<Vec<StatusHistoryEntry>>,
    pub areas: Option<Vec<AreaSave>>,
}

#[derive(Debug)]
pub enum InvalidParkSave {
    EmptyNameHistory,
    BlankName(usize),
    BlankArea(usize),
    UnknownArea(usize, Uuid),
    DuplicateArea(usize, Uuid),
}

impl std::fmt::Display for InvalidParkSave {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyNameHistory => {
                f.write_str("A Park needs at least one name, the last being its current name")
            }
            Self::BlankName(index) => write!(f, "name_history[{index}].name must not be blank"),
            Self::BlankArea(index) => write!(f, "areas[{index}].name must not be blank"),
            Self::UnknownArea(_, id) => write!(f, "Area {id} is not one of this Park's Areas"),
            Self::DuplicateArea(_, id) => write!(f, "Area {id} was sent twice"),
        }
    }
}

pub enum ParkSave {
    Create {
        name: String,
        country: Country,
    },
    Rename {
        name: String,
        first_used: Option<crate::models::PartialDate>,
    },
    CorrectName {
        name: String,
        first_used: Option<crate::models::PartialDate>,
    },
    ChangeCountry(Country),
    ChangeStatus {
        entry: StatusHistoryEntry,
        replace: bool,
    },
    Sections(ParkSections),
}

pub enum ParkSaveResult {
    Saved(Park),
    Pending,
    NotFound,
    Stale,
    Unchanged,
    NotOnboarded,
    UnsupportedEdit,
    Banned,
    TermsOutdated,
    Invalid(InvalidParkSave),
}

impl Park {
    // See ADR 0012, ADR 0016 and ADR 0018.
    pub async fn save_revision(
        target: Option<(Uuid, i64)>,
        contributor_id: i64,
        edit: ParkSave,
    ) -> laravel::Result<ParkSaveResult> {
        Self::save(
            target.map(|(id, version)| (id, Some(version))),
            Some(contributor_id),
            edit,
        )
        .await
    }

    pub(crate) async fn save_as_system(
        target: Option<Uuid>,
        edit: ParkSave,
    ) -> laravel::Result<ParkSaveResult> {
        Self::save(target.map(|id| (id, None)), None, edit).await
    }

    async fn save(
        target: Option<(Uuid, Option<i64>)>,
        contributor_id: Option<i64>,
        edit: ParkSave,
    ) -> laravel::Result<ParkSaveResult> {
        db::transaction(async move |_| {
            let pending = if let Some(contributor_id) = contributor_id {
                let author = User::query()
                    .filter(User::id.eq(contributor_id))
                    .filter(User::email.is_not_null() & User::terms_accepted_at.is_not_null())
                    .shared_lock()
                    .first()
                    .await?;
                let Some(author) = author else {
                    return Ok(ParkSaveResult::NotOnboarded);
                };
                if !author.has_completed_onboarding() {
                    return Ok(ParkSaveResult::NotOnboarded);
                }
                // See ADR 0013.
                if author.banned_at.is_some() {
                    return Ok(ParkSaveResult::Banned);
                }
                if author.needs_terms() {
                    return Ok(ParkSaveResult::TermsOutdated);
                }
                author.review_passed_at.is_none()
            } else {
                false
            };
            let park = if let Some((id, version)) = target {
                let Some(park) = Park::query()
                    .filter(Park::id.eq(id))
                    .lock_for_update()
                    .first()
                    .await?
                else {
                    return Ok(ParkSaveResult::NotFound);
                };
                if version.is_some_and(|version| park.version != version) {
                    return Ok(ParkSaveResult::Stale);
                }
                Some(park)
            } else {
                None
            };
            let id = park
                .as_ref()
                .map_or_else(laravel::str::uuid7, |park| park.id);
            let before_names = if park.is_some() {
                read_names(id).await?
            } else {
                Vec::new()
            };
            let before_statuses = if park.is_some()
                && (matches!(&edit, ParkSave::ChangeStatus { .. })
                    || matches!(&edit, ParkSave::Sections(sections) if sections.statuses.is_some()))
            {
                read_statuses(id).await?
            } else {
                Vec::new()
            };
            let ParkSections {
                country,
                names,
                statuses,
                areas,
            } = match (park.is_some(), edit) {
                (false, ParkSave::Create { name, country }) => ParkSections {
                    names: Some(vec![NameHistoryEntry {
                        name,
                        first_used: None,
                    }]),
                    country: Some(country),
                    ..ParkSections::default()
                },
                (_, ParkSave::Sections(sections)) => sections,
                (true, ParkSave::Rename { name, first_used }) => {
                    let mut names = before_names.clone();
                    names.push(NameHistoryEntry { name, first_used });
                    ParkSections {
                        names: Some(names),
                        ..ParkSections::default()
                    }
                }
                (true, ParkSave::CorrectName { name, first_used }) => {
                    let mut names = before_names.clone();
                    let Some(last) = names.last_mut() else {
                        return Ok(ParkSaveResult::Invalid(InvalidParkSave::EmptyNameHistory));
                    };
                    *last = NameHistoryEntry { name, first_used };
                    ParkSections {
                        names: Some(names),
                        ..ParkSections::default()
                    }
                }
                (true, ParkSave::ChangeCountry(country)) => ParkSections {
                    country: Some(country),
                    ..ParkSections::default()
                },
                (true, ParkSave::ChangeStatus { entry, replace }) => {
                    let mut statuses = before_statuses.clone();
                    if replace {
                        statuses.pop();
                    }
                    statuses.push(entry);
                    ParkSections {
                        statuses: Some(statuses),
                        ..ParkSections::default()
                    }
                }
                _ => return Ok(ParkSaveResult::UnsupportedEdit),
            };
            let name = if let Some(names) = &names {
                let Some(last) = names.last() else {
                    return Ok(ParkSaveResult::Invalid(InvalidParkSave::EmptyNameHistory));
                };
                if let Some(index) = names.iter().position(|entry| entry.name.trim().is_empty()) {
                    return Ok(ParkSaveResult::Invalid(InvalidParkSave::BlankName(index)));
                }
                last.name.clone()
            } else if let Some(park) = &park {
                park.name.clone()
            } else {
                return Ok(ParkSaveResult::Invalid(InvalidParkSave::EmptyNameHistory));
            };
            let country = match (country, &park) {
                (Some(country), _) => country.to_string(),
                (None, Some(park)) => park.country.clone(),
                (None, None) => return Ok(ParkSaveResult::UnsupportedEdit),
            };
            let areas = if let Some(areas) = areas {
                match area_changes(id, areas).await? {
                    Ok(changes) => changes,
                    Err(error) => return Ok(ParkSaveResult::Invalid(error)),
                }
            } else {
                None
            };
            let changes = ParkChanges {
                name: FieldChange::between(park.as_ref().map(|park| &park.name), &name),
                country: FieldChange::between(park.as_ref().map(|park| &park.country), &country),
                name_history: names
                    .as_ref()
                    .and_then(|names| HistoryChange::between(&before_names, names)),
                status_history: statuses
                    .as_ref()
                    .and_then(|statuses| HistoryChange::between(&before_statuses, statuses)),
                areas,
            };
            if changes.is_empty() {
                return Ok(ParkSaveResult::Unchanged);
            }
            let names = names.filter(|_| changes.name_history.is_some());
            let statuses = statuses.filter(|_| changes.status_history.is_some());
            let areas = changes.areas.clone();
            let contributor_id = match contributor_id {
                Some(id) => id,
                None => User::system().await?.id,
            };
            create!(Revision {
                record_type: RecordType::Park,
                record_id: id,
                contributor_id,
                changes: Json(changes),
                schema_version: ParkChanges::SCHEMA_VERSION,
                accepted_at: (!pending).then(laravel::now),
            })
            .await?;
            if pending {
                return Ok(ParkSaveResult::Pending);
            }

            let park =
                Self::write_revision(id, park, name, country, names, statuses, areas).await?;
            Ok(ParkSaveResult::Saved(park))
        })
        .await
    }

    pub(super) async fn write_revision(
        id: Uuid,
        park: Option<Park>,
        name: String,
        country: String,
        names: Option<Vec<NameHistoryEntry>>,
        statuses: Option<Vec<StatusHistoryEntry>>,
        areas: Option<AreasChange>,
    ) -> laravel::Result<Park> {
        let park = if let Some(mut park) = park {
            let version = park.version + 1;
            update!(park {
                name,
                country,
                version
            })
            .await?;
            park
        } else {
            create!(Park { id, name, country }).await?
        };
        if let Some(names) = names {
            ParkNameHistory::query()
                .filter(ParkNameHistory::park_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in names.into_iter().enumerate() {
                let (first_used_date, first_used_precision) =
                    entry.first_used.map(PartialDate::to_stored).unzip();
                create!(ParkNameHistory {
                    park_id: id,
                    position: position as i32,
                    name: entry.name,
                    first_used_date,
                    first_used_precision,
                })
                .await?;
            }
        }
        if let Some(statuses) = statuses {
            ParkStatusHistory::query()
                .filter(ParkStatusHistory::park_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in statuses.into_iter().enumerate() {
                let (began_date, began_precision) = entry.began.map(PartialDate::to_stored).unzip();
                create!(ParkStatusHistory {
                    park_id: id,
                    position: position as i32,
                    status: entry.status,
                    began_date,
                    began_precision,
                })
                .await?;
            }
        }
        if let Some(areas) = areas {
            write_areas(id, areas).await?;
        }
        record_change(id).await?;
        Ok(park)
    }
}

pub(super) async fn record_change(id: Uuid) -> laravel::Result<()> {
    create!(Change {
        record_type: RecordType::Park,
        record_id: id
    })
    .await?;
    Ok(())
}

pub(super) async fn read_names(id: Uuid) -> laravel::Result<Vec<NameHistoryEntry>> {
    Ok(ParkNameHistory::query()
        .filter(ParkNameHistory::park_id.eq(id))
        .order_by(ParkNameHistory::position)
        .get()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

pub(super) async fn read_statuses(id: Uuid) -> laravel::Result<Vec<StatusHistoryEntry>> {
    Ok(ParkStatusHistory::query()
        .filter(ParkStatusHistory::park_id.eq(id))
        .order_by(ParkStatusHistory::position)
        .get()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

// See ADR 0008 and ADR 0012.
async fn area_changes(
    park_id: Uuid,
    wanted: Vec<AreaSave>,
) -> laravel::Result<Result<Option<AreasChange>, InvalidParkSave>> {
    let current = Area::query()
        .filter(Area::park_id.eq(park_id))
        .order_by(Area::name)
        .order_by(Area::id)
        .get()
        .await?;
    let by_id: HashMap<_, _> = current.iter().map(|area| (area.id, &area.name)).collect();
    let mut kept = HashSet::new();
    let mut change = AreasChange::default();
    for (index, area) in wanted.into_iter().enumerate() {
        if area.name.trim().is_empty() {
            return Ok(Err(InvalidParkSave::BlankArea(index)));
        }
        if let Some(id) = area.id {
            let Some(&previous) = by_id.get(&id) else {
                return Ok(Err(InvalidParkSave::UnknownArea(index, id)));
            };
            if !kept.insert(id) {
                return Ok(Err(InvalidParkSave::DuplicateArea(index, id)));
            }
            if let Some(name) = FieldChange::between(Some(previous), &area.name) {
                change.changed.push(AreaChange { id, name });
            }
        } else {
            change.added.push(RevisedArea {
                id: laravel::str::uuid7(),
                name: area.name,
            });
        }
    }
    change.removed = current
        .into_iter()
        .filter(|area| !kept.contains(&area.id))
        .map(|area| RevisedArea {
            id: area.id,
            name: area.name,
        })
        .collect();
    Ok(Ok((!change.is_empty()).then_some(change)))
}

async fn write_areas(park_id: Uuid, changes: AreasChange) -> laravel::Result<()> {
    for area in changes.removed {
        Area::query().filter(Area::id.eq(area.id)).delete().await?;
    }
    for area in changes.changed {
        if let Some(name) = area.name.to {
            Area::query()
                .filter(Area::id.eq(area.id))
                .update()
                .name(name)
                .await?;
        }
    }
    for RevisedArea { id, name } in changes.added {
        create!(Area { id, park_id, name }).await?;
    }
    Ok(())
}
