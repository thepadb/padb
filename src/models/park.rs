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
use serde_json::{Map, Value};

use crate::http::resources::ParkResource;
use crate::http::resources::resort::ResortRefResource;
use crate::models::placed::Placed;
use crate::models::resort::Resort;
use crate::models::revision::{
    CurrentRecord, Direction, FieldChange, HistoryChange, LockedRecord, NameHistoryChange,
    NameHistoryEntry, RecordQuery, RecordType, Revision, RevisionDescription, RevisionRecord,
    RevisionState, planned,
};
use crate::models::{
    Country, DatePrecision, Event, MeetAndGreet, Operator, PartialDate, Restaurant, Ride, Shop,
    Show, User, WalkThrough,
};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StatusHistoryEntry {
    pub status: ParkStatus,
    pub began: Option<PartialDate>,
}

/// An Operator as a Revision recorded it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OperatorRef {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OperatorHistoryEntry {
    pub operator: OperatorRef,
    pub took_over: Option<PartialDate>,
}

// An Operator's rename leaves the entry the same, so earlier diffs still fit
impl PartialEq for OperatorHistoryEntry {
    fn eq(&self, other: &Self) -> bool {
        self.operator.id == other.operator.id && self.took_over == other.took_over
    }
}

/// An Operator History entry as sent to be saved.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperatorHistorySave {
    pub operator: Uuid,
    pub took_over: Option<PartialDate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct RevisedArea {
    id: Uuid,
    name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct AreaChange {
    id: Uuid,
    name: FieldChange<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
struct AreasChange {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    added: Vec<RevisedArea>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    removed: Vec<RevisedArea>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    changed: Vec<AreaChange>,
}

impl AreasChange {
    fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct ParkChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    country: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resort: Option<FieldChange<Uuid>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_history: Option<NameHistoryChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_history: Option<HistoryChange<StatusHistoryEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    areas: Option<AreasChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    operator_history: Option<HistoryChange<OperatorHistoryEntry>>,
}

impl ParkChanges {
    const SCHEMA_VERSION: i32 = 1;

    fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.country.is_none()
            && self.resort.is_none()
            && self.name_history.is_none()
            && self.status_history.is_none()
            && self.areas.is_none()
            && self.operator_history.is_none()
    }

    fn decode(schema_version: i32, changes: &Map<String, Value>) -> laravel::Result<Self> {
        if schema_version != Self::SCHEMA_VERSION {
            return Err(laravel::abort_with(
                409,
                format!(
                    "Unsupported Park Revision schema version {}",
                    schema_version
                ),
            ));
        }
        Ok(Self::deserialize(Value::Object(changes.clone()))?)
    }

    fn is_creation(&self) -> bool {
        self.name
            .as_ref()
            .is_some_and(|name| name.from.is_none() && name.to.is_some())
    }
}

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
    pub resort_id: Option<Uuid>,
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
pub struct ParkOperatorHistory {
    pub id: i64,
    pub park_id: Uuid,
    pub position: i32,
    pub operator_id: Uuid,
    pub took_over_date: Option<Date>,
    pub took_over_precision: Option<DatePrecision>,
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
    pub resort: Option<ResortRefResource>,
    pub areas: Vec<Area>,
    pub names: Vec<NameHistoryEntry>,
    pub statuses: Vec<StatusHistoryEntry>,
    pub operators: Vec<OperatorHistoryEntry>,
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
            .filter(ParkStatusHistory::park_id.is_in(ids.clone()))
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
        let entries = ParkOperatorHistory::query()
            .filter(ParkOperatorHistory::park_id.is_in(ids))
            .order_by(ParkOperatorHistory::position)
            .get()
            .await?;
        for (park_id, entry) in name_operators(entries).await? {
            details.entry(park_id).or_default().operators.push(entry);
        }
        Ok(details)
    }

    pub async fn for_parks(parks: &[Park]) -> laravel::Result<HashMap<Uuid, Self>> {
        let mut details = Self::load(parks.iter().map(|park| park.id).collect()).await?;
        let ids: HashSet<_> = parks.iter().filter_map(|park| park.resort_id).collect();
        if !ids.is_empty() {
            let resorts: HashMap<_, _> = Resort::query()
                .find_many(ids)
                .await?
                .into_iter()
                .map(|resort| (resort.id, ResortRefResource::from(&resort)))
                .collect();
            for park in parks {
                if let Some(resort) = park.resort_id.and_then(|id| resorts.get(&id)) {
                    details.entry(park.id).or_default().resort = Some(resort.clone());
                }
            }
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
pub struct ParkFields {
    pub country: Option<Country>,
    pub names: Option<Vec<NameHistoryEntry>>,
    pub statuses: Option<Vec<StatusHistoryEntry>>,
    pub areas: Option<Vec<AreaSave>>,
    pub operators: Option<Vec<OperatorHistorySave>>,
}

#[derive(Debug)]
pub enum InvalidParkSave {
    EmptyNameHistory,
    BlankName(usize),
    BlankArea(usize),
    UnknownArea(usize, Uuid),
    DuplicateArea(usize, Uuid),
    UnknownOperator(usize),
    UnknownResort,
    ResortCountryMismatch,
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
            Self::UnknownOperator(index) => write!(
                f,
                "operator_history[{index}].operator is not an existing Operator"
            ),
            Self::UnknownResort => f.write_str("Choose an existing Resort."),
            Self::ResortCountryMismatch => {
                f.write_str("The Park and its Resort must be in the same country.")
            }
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
    ChangeResort(Option<Uuid>),
    ChangeStatus {
        entry: StatusHistoryEntry,
        replace: bool,
    },
    Fields(ParkFields),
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
                    || matches!(&edit, ParkSave::Fields(fields) if fields.statuses.is_some()))
            {
                read_statuses(id).await?
            } else {
                Vec::new()
            };
            let before_resort = park.as_ref().and_then(|park| park.resort_id);
            let resort_id = match &edit {
                ParkSave::ChangeResort(resort) => *resort,
                _ => before_resort,
            };
            let ParkFields {
                country,
                names,
                statuses,
                areas,
                operators,
            } = match (park.is_some(), edit) {
                (false, ParkSave::Create { name, country }) => ParkFields {
                    names: Some(vec![NameHistoryEntry {
                        name,
                        first_used: None,
                    }]),
                    country: Some(country),
                    ..ParkFields::default()
                },
                (_, ParkSave::Fields(fields)) => fields,
                (true, ParkSave::Rename { name, first_used }) => {
                    let mut names = before_names.clone();
                    names.push(NameHistoryEntry { name, first_used });
                    ParkFields {
                        names: Some(names),
                        ..ParkFields::default()
                    }
                }
                (true, ParkSave::CorrectName { name, first_used }) => {
                    let mut names = before_names.clone();
                    let Some(last) = names.last_mut() else {
                        return Ok(ParkSaveResult::Invalid(InvalidParkSave::EmptyNameHistory));
                    };
                    *last = NameHistoryEntry { name, first_used };
                    ParkFields {
                        names: Some(names),
                        ..ParkFields::default()
                    }
                }
                (true, ParkSave::ChangeCountry(country)) => ParkFields {
                    country: Some(country),
                    ..ParkFields::default()
                },
                (true, ParkSave::ChangeResort(_)) => ParkFields::default(),
                (true, ParkSave::ChangeStatus { entry, replace }) => {
                    let mut statuses = before_statuses.clone();
                    if replace {
                        statuses.pop();
                    }
                    statuses.push(entry);
                    ParkFields {
                        statuses: Some(statuses),
                        ..ParkFields::default()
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
            if let Some(error) = invalid_resort(resort_id, &country).await? {
                return Ok(ParkSaveResult::Invalid(error));
            }
            let areas = if let Some(areas) = areas {
                match area_changes(id, areas).await? {
                    Ok(changes) => changes,
                    Err(error) => return Ok(ParkSaveResult::Invalid(error)),
                }
            } else {
                None
            };
            let (before_operators, operators) = if let Some(wanted) = operators {
                let before = if park.is_some() {
                    read_operators(id).await?
                } else {
                    Vec::new()
                };
                let locked = lock_operators(wanted.iter().map(|entry| entry.operator)).await?;
                let mut entries = Vec::with_capacity(wanted.len());
                for (index, entry) in wanted.into_iter().enumerate() {
                    let Some(name) = locked.get(&entry.operator) else {
                        return Ok(ParkSaveResult::Invalid(InvalidParkSave::UnknownOperator(
                            index,
                        )));
                    };
                    entries.push(OperatorHistoryEntry {
                        operator: OperatorRef {
                            id: entry.operator,
                            name: name.clone(),
                        },
                        took_over: entry.took_over,
                    });
                }
                (before, Some(entries))
            } else {
                (Vec::new(), None)
            };
            let changes = ParkChanges {
                name: FieldChange::between(park.as_ref().map(|park| &park.name), &name),
                country: FieldChange::between(park.as_ref().map(|park| &park.country), &country),
                resort: (before_resort != resort_id).then_some(FieldChange {
                    from: before_resort,
                    to: resort_id,
                }),
                name_history: names
                    .as_ref()
                    .and_then(|names| HistoryChange::between(&before_names, names)),
                status_history: statuses
                    .as_ref()
                    .and_then(|statuses| HistoryChange::between(&before_statuses, statuses)),
                areas,
                operator_history: operators
                    .as_ref()
                    .and_then(|operators| HistoryChange::between(&before_operators, operators)),
            };
            if changes.is_empty() {
                return Ok(ParkSaveResult::Unchanged);
            }
            let names = names.filter(|_| changes.name_history.is_some());
            let statuses = statuses.filter(|_| changes.status_history.is_some());
            let areas = changes.areas.clone();
            let operators = operators.filter(|_| changes.operator_history.is_some());
            let contributor_id = match contributor_id {
                Some(id) => id,
                None => User::system().await?.id,
            };
            // See ADR 0012.
            let Value::Object(changes) = serde_json::to_value(changes)? else {
                unreachable!("Park Changes serialize as an object");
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

            let park = Self::write_revision(
                id, park, name, country, resort_id, names, statuses, areas, operators,
            )
            .await?;
            Ok(ParkSaveResult::Saved(park))
        })
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn write_revision(
        id: Uuid,
        park: Option<Park>,
        name: String,
        country: String,
        resort_id: Option<Uuid>,
        names: Option<Vec<NameHistoryEntry>>,
        statuses: Option<Vec<StatusHistoryEntry>>,
        areas: Option<AreasChange>,
        operators: Option<Vec<OperatorHistoryEntry>>,
    ) -> laravel::Result<Park> {
        let park = if let Some(mut park) = park {
            let version = park.version + 1;
            update!(park {
                name,
                country,
                resort_id,
                version
            })
            .await?;
            park
        } else {
            create!(Park {
                id,
                name,
                country,
                resort_id
            })
            .await?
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
        if let Some(operators) = operators {
            ParkOperatorHistory::query()
                .filter(ParkOperatorHistory::park_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in operators.into_iter().enumerate() {
                let (took_over_date, took_over_precision) =
                    entry.took_over.map(PartialDate::to_stored).unzip();
                create!(ParkOperatorHistory {
                    park_id: id,
                    position: position as i32,
                    operator_id: entry.operator.id,
                    took_over_date,
                    took_over_precision,
                })
                .await?;
            }
        }
        RecordType::Park.record_change(id).await?;
        Ok(park)
    }
}

// See ADR 0009.
async fn invalid_resort(
    resort: Option<Uuid>,
    country: &str,
) -> laravel::Result<Option<InvalidParkSave>> {
    let Some(id) = resort else {
        return Ok(None);
    };
    // Keep the Resort's country and existence stable until the Park's save commits.
    let resort = Resort::query()
        .filter(Resort::id.eq(id))
        .shared_lock()
        .first()
        .await?;
    Ok(match resort {
        None => Some(InvalidParkSave::UnknownResort),
        Some(resort) if resort.country != country => Some(InvalidParkSave::ResortCountryMismatch),
        Some(_) => None,
    })
}

async fn read_names(id: Uuid) -> laravel::Result<Vec<NameHistoryEntry>> {
    Ok(ParkNameHistory::query()
        .filter(ParkNameHistory::park_id.eq(id))
        .order_by(ParkNameHistory::position)
        .get()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

async fn read_statuses(id: Uuid) -> laravel::Result<Vec<StatusHistoryEntry>> {
    Ok(ParkStatusHistory::query()
        .filter(ParkStatusHistory::park_id.eq(id))
        .order_by(ParkStatusHistory::position)
        .get()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

async fn read_operators(id: Uuid) -> laravel::Result<Vec<OperatorHistoryEntry>> {
    let entries = ParkOperatorHistory::query()
        .filter(ParkOperatorHistory::park_id.eq(id))
        .order_by(ParkOperatorHistory::position)
        .get()
        .await?;
    Ok(name_operators(entries)
        .await?
        .into_iter()
        .map(|(_, entry)| entry)
        .collect())
}

/// Each entry with its Operator's current name, beside its Park's ID, in the order given.
async fn name_operators(
    entries: Vec<ParkOperatorHistory>,
) -> laravel::Result<Vec<(Uuid, OperatorHistoryEntry)>> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let ids: HashSet<Uuid> = entries.iter().map(|entry| entry.operator_id).collect();
    let names: HashMap<_, _> = Operator::query()
        .find_many(ids)
        .await?
        .into_iter()
        .map(|operator| (operator.id, operator.name))
        .collect();
    Ok(entries
        .into_iter()
        .filter_map(|entry| {
            let name = names.get(&entry.operator_id)?.clone();
            let took_over =
                PartialDate::read_stored(entry.took_over_date, entry.took_over_precision);
            Some((
                entry.park_id,
                OperatorHistoryEntry {
                    operator: OperatorRef {
                        id: entry.operator_id,
                        name,
                    },
                    took_over,
                },
            ))
        })
        .collect())
}

/// The names of those of `ids` that exist, held so none is Removed before the save ends.
async fn lock_operators(
    ids: impl IntoIterator<Item = Uuid>,
) -> laravel::Result<HashMap<Uuid, String>> {
    let ids: HashSet<Uuid> = ids.into_iter().collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(Operator::query()
        .filter(Operator::id.is_in(ids.into_iter().collect::<Vec<_>>()))
        .order_by(Operator::id)
        .shared_lock()
        .get()
        .await?
        .into_iter()
        .map(|operator| (operator.id, operator.name))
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
    if !changes.removed.is_empty() {
        let area_names: HashMap<Uuid, &str> = changes
            .removed
            .iter()
            .map(|area| (area.id, area.name.as_str()))
            .collect();
        let removed_ids: Vec<Uuid> = changes.removed.iter().map(|area| area.id).collect();
        let mut by_area: HashMap<Uuid, Vec<String>> = HashMap::new();
        for (area_id, name) in Ride::area_tags(&removed_ids)
            .await?
            .into_iter()
            .chain(Show::area_tags(&removed_ids).await?)
            .chain(MeetAndGreet::area_tags(&removed_ids).await?)
            .chain(WalkThrough::area_tags(&removed_ids).await?)
            .chain(Restaurant::area_tags(&removed_ids).await?)
            .chain(Shop::area_tags(&removed_ids).await?)
        {
            by_area.entry(area_id).or_default().push(name);
        }
        if !by_area.is_empty() {
            let mut details = Vec::new();
            for area in &changes.removed {
                if let Some(records) = by_area.get(&area.id) {
                    let area_name = area_names.get(&area.id).copied().unwrap_or("");
                    details.push(format!("{area_name} ({})", records.join(", ")));
                }
            }
            laravel::validation::invalid!(
                areas => format!(
                    "Move or remove these records before removing their Area: {}.",
                    details.join("; ")
                )
            );
        }
    }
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

pub(super) struct ParkRevisionRecord;

struct LockedPark(Option<Park>);

struct CurrentPark {
    park: Park,
    details: ParkDetails,
}

// See ADR 0012.
impl RevisionRecord for ParkRevisionRecord {
    fn label(&self) -> &'static str {
        "Park"
    }

    fn key(&self) -> &'static str {
        "park"
    }

    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription> {
        let changes = ParkChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(RevisionDescription {
            creation: changes.is_creation(),
            changes: serde_json::to_value(&changes)?,
            proposed_name: changes.name.and_then(|name| name.to),
        })
    }

    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>> {
        Box::pin(async move {
            let park = Park::query()
                .filter(Park::id.eq(id))
                .lock_for_update()
                .first()
                .await?;
            Ok(Box::new(LockedPark(park)) as Box<dyn LockedRecord>)
        })
    }

    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()> {
        Box::pin(async move {
            let groups: Vec<_> = [
                ("Rides", Ride::names_at_park(id).await?),
                ("Shows", Show::names_at_park(id).await?),
                ("Meet & Greets", MeetAndGreet::names_at_park(id).await?),
                ("Walk-throughs", WalkThrough::names_at_park(id).await?),
                ("Restaurants", Restaurant::names_at_park(id).await?),
                ("Shops", Shop::names_at_park(id).await?),
                ("Events", Event::names_at_park(id).await?),
            ]
            .into_iter()
            .filter(|(_, names)| !names.is_empty())
            .collect();
            if !groups.is_empty() {
                let what = match groups.as_slice() {
                    [(kind, _)] => *kind,
                    _ => "records",
                };
                let names: Vec<_> = groups.into_iter().flat_map(|(_, names)| names).collect();
                laravel::validation::invalid!(
                    revision => format!(
                        "This Park still has {what}: {}. Remove them before removing the Park.",
                        names.join(", ")
                    )
                );
            }
            Park::query().filter(Park::id.eq(id)).delete().await?;
            Ok(())
        })
    }

    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>> {
        Box::pin(async move {
            Ok(Park::query()
                .find_many(ids)
                .await?
                .into_iter()
                .map(|park| (park.id, park.name))
                .collect())
        })
    }

    fn current(
        &self,
        ids: HashSet<Uuid>,
    ) -> RecordQuery<'_, HashMap<Uuid, Box<dyn CurrentRecord>>> {
        Box::pin(async move {
            let parks = Park::query().find_many(ids).await?;
            let mut details = ParkDetails::for_parks(&parks).await?;
            Ok(parks
                .into_iter()
                .map(|park| {
                    let id = park.id;
                    let details = details.remove(&id).unwrap_or_default();
                    (
                        id,
                        Box::new(CurrentPark { park, details }) as Box<dyn CurrentRecord>,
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
        let changes = ParkChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(preview_skipped(
            revision,
            &changes,
            None,
            &ParkDetails::default(),
            since,
        ))
    }
}

impl CurrentRecord for CurrentPark {
    fn name(&self) -> &str {
        &self.park.name
    }

    fn resource(&self) -> laravel::Result<Value> {
        Ok(serde_json::to_value(ParkResource::from_park(
            &self.park,
            &self.details,
        ))?)
    }

    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>> {
        let changes = ParkChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(preview_skipped(
            revision,
            &changes,
            Some(&self.park),
            &self.details,
            since,
        ))
    }
}

impl LockedRecord for LockedPark {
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
            let changes = ParkChanges::decode(revision.schema_version, &revision.changes.0)?;
            apply_revision(revision, &changes, self.0, since, direction).await
        })
    }
}

fn preview_skipped(
    revision: &Revision,
    changes: &ParkChanges,
    park: Option<&Park>,
    details: &ParkDetails,
    since: &[String],
) -> Vec<String> {
    let direction = if revision.state == RevisionState::Accepted {
        Direction::Undo
    } else {
        Direction::Apply
    };
    plan_revision(revision, changes, park, details, since, direction).skipped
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

struct RevisionPlan {
    name: Option<String>,
    country: Option<String>,
    resort: Option<Option<Uuid>>,
    names: Option<Vec<NameHistoryEntry>>,
    statuses: Option<Vec<StatusHistoryEntry>>,
    areas: Option<AreasChange>,
    operators: Option<Vec<OperatorHistoryEntry>>,
    skipped: Vec<String>,
}

async fn apply_revision(
    revision: &Revision,
    changes: &ParkChanges,
    park: Option<Park>,
    since: &[String],
    direction: Direction,
) -> laravel::Result<Vec<String>> {
    let id = revision.record_id;
    let mut details = ParkDetails::default();
    if changes.name_history.is_some() {
        details.names = read_names(id).await?;
    }
    if changes.status_history.is_some() {
        details.statuses = read_statuses(id).await?;
    }
    if changes.areas.is_some() {
        details.areas = Area::query().filter(Area::park_id.eq(id)).get().await?;
    }
    if changes.operator_history.is_some() {
        details.operators = read_operators(id).await?;
    }
    let RevisionPlan {
        name,
        mut country,
        mut resort,
        names,
        statuses,
        areas,
        mut operators,
        mut skipped,
    } = plan_revision(revision, changes, park.as_ref(), &details, since, direction);
    let before_resort = park.as_ref().and_then(|park| park.resort_id);
    let before_country = park.as_ref().map(|park| park.country.as_str());
    if let Some(code) = country.as_deref().or(before_country)
        && let Some(error) = invalid_resort(resort.unwrap_or(before_resort), code).await?
    {
        if direction == Direction::Undo {
            if country.take().is_some() {
                skipped.push("country".to_owned());
            }
            if resort.take().is_some() {
                skipped.push("resort".to_owned());
            }
        } else {
            laravel::validation::invalid!(revision => error.to_string());
        }
    }
    if let Some(entries) = &operators {
        let locked = lock_operators(entries.iter().map(|entry| entry.operator.id)).await?;
        if !entries
            .iter()
            .all(|entry| locked.contains_key(&entry.operator.id))
        {
            if direction == Direction::Undo {
                operators = None;
                skipped.push("operator_history".to_owned());
            } else {
                laravel::validation::invalid!(
                    revision => "This Operator History names an Operator that no longer exists."
                );
            }
        }
    }
    if name.is_some()
        || country.is_some()
        || resort.is_some()
        || names.is_some()
        || statuses.is_some()
        || areas.is_some()
        || operators.is_some()
    {
        let name = name
            .or_else(|| park.as_ref().map(|park| park.name.clone()))
            .ok_or_else(|| laravel::Error::msg("A Park needs a name"))?;
        let country = country
            .or_else(|| park.as_ref().map(|park| park.country.clone()))
            .ok_or_else(|| laravel::Error::msg("A Park needs a country"))?;
        Park::write_revision(
            id,
            park,
            name,
            country,
            resort.unwrap_or(before_resort),
            names,
            statuses,
            areas,
            operators,
        )
        .await?;
    }
    Ok(skipped)
}

// See ADR 0012 and ADR 0018.
fn plan_revision(
    revision: &Revision,
    changes: &ParkChanges,
    park: Option<&Park>,
    details: &ParkDetails,
    since: &[String],
    direction: Direction,
) -> RevisionPlan {
    let undo = direction == Direction::Undo;
    let superseded = &revision.superseded_fields.0;
    let eligible = |field: &str| {
        !since.iter().any(|changed| changed == field)
            && !(undo && superseded.iter().any(|skipped| skipped == field))
    };
    let mut name = changes
        .name
        .as_ref()
        .filter(|_| eligible("name"))
        .and_then(|change| field_value(change, park.map(|park| &park.name), undo));
    let country = changes
        .country
        .as_ref()
        .filter(|_| eligible("country"))
        .and_then(|change| field_value(change, park.map(|park| &park.country), undo));
    let resort = changes.resort.as_ref().and_then(|change| {
        planned(
            eligible("resort"),
            undo,
            change,
            park.and_then(|park| park.resort_id.as_ref()),
        )
    });
    let mut names = if let Some(change) = changes
        .name_history
        .as_ref()
        .filter(|_| eligible("name_history"))
    {
        if undo {
            change.reverted_from(&details.names)
        } else {
            change.applied_to(&details.names)
        }
    } else {
        None
    };
    let statuses = if let Some(change) = changes
        .status_history
        .as_ref()
        .filter(|_| eligible("status_history"))
    {
        if undo {
            change.reverted_from(&details.statuses)
        } else {
            change.applied_to(&details.statuses)
        }
    } else {
        None
    };
    let areas = if let Some(change) = changes.areas.as_ref().filter(|_| eligible("areas")) {
        area_change(change, &details.areas, undo)
    } else {
        None
    };
    let operators = changes
        .operator_history
        .as_ref()
        .filter(|_| eligible("operator_history"))
        .and_then(|change| {
            if undo {
                change.reverted_from(&details.operators)
            } else {
                change.applied_to(&details.operators)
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
        ("resort", changes.resort.is_some(), resort.is_some()),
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
        (
            "operator_history",
            changes.operator_history.is_some(),
            operators.is_some(),
        ),
    ]
    .into_iter()
    .filter(|(field, changed, applied)| {
        *changed && !applied && !(undo && superseded.iter().any(|skipped| skipped == field))
    })
    .map(|(field, _, _)| field.to_owned())
    .collect();
    RevisionPlan {
        name,
        country,
        resort,
        names,
        statuses,
        areas,
        operators,
        skipped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_park_revision_decodes_its_typed_changes() {
        let payload = json!({ "name": { "from": null, "to": "A Park" } });
        let changes = ParkChanges::decode(1, payload.as_object().unwrap()).unwrap();
        assert!(changes.is_creation());
        assert_eq!(serde_json::to_value(changes).unwrap(), payload);
    }

    #[test]
    fn an_empty_park_revision_has_no_changes() {
        let changes = ParkChanges::decode(1, &Map::new()).unwrap();
        assert!(changes.is_empty());
        assert!(!changes.is_creation());
    }

    #[test]
    fn an_unsupported_schema_version_names_the_record_type() {
        let error = ParkChanges::decode(2, &Map::new()).unwrap_err();
        assert_eq!(error.status().as_u16(), 409);
        assert!(error.to_string().contains("Park Revision schema version 2"));
    }
}
