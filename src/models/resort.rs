//! Resort and history models. See ADR 0024.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::http::resources::resort::ResortResource;

use super::operator::{lock_operators, name_operators, resolve_operators};
use super::revision::{
    CurrentRecord, Direction, FieldChange, HistoryChange, LockedRecord, NameHistoryChange,
    NameHistoryEntry, RecordQuery, RecordType, Revision, RevisionDescription, RevisionRecord,
    RevisionState,
};
use super::{
    Country, DatePrecision, District, Hotel, OperatorHistoryEntry, OperatorHistorySave, Park,
    ParkStatus, PartialDate, StatusHistoryEntry, User,
};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct ResortChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    country: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_history: Option<NameHistoryChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_history: Option<HistoryChange<StatusHistoryEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    operator_history: Option<HistoryChange<OperatorHistoryEntry>>,
}

impl ResortChanges {
    const SCHEMA_VERSION: i32 = 1;

    fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.country.is_none()
            && self.name_history.is_none()
            && self.status_history.is_none()
            && self.operator_history.is_none()
    }

    fn decode(schema_version: i32, changes: &Map<String, Value>) -> laravel::Result<Self> {
        if schema_version != Self::SCHEMA_VERSION {
            return Err(laravel::abort_with(
                409,
                format!(
                    "Unsupported Resort Revision schema version {}",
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

#[model]
pub struct Resort {
    pub id: Uuid,
    pub name: String,
    pub country: String,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ResortStatusHistory {
    pub id: i64,
    pub resort_id: Uuid,
    pub position: i32,
    pub status: ParkStatus,
    pub began_date: Option<Date>,
    pub began_precision: Option<DatePrecision>,
}

#[model]
pub struct ResortOperatorHistory {
    pub id: i64,
    pub resort_id: Uuid,
    pub position: i32,
    pub operator_id: Uuid,
    pub took_over_date: Option<Date>,
    pub took_over_precision: Option<DatePrecision>,
}

#[model]
pub struct ResortNameHistory {
    pub id: i64,
    pub resort_id: Uuid,
    pub position: i32,
    pub name: String,
    pub first_used_date: Option<Date>,
    pub first_used_precision: Option<DatePrecision>,
}

impl From<ResortNameHistory> for NameHistoryEntry {
    fn from(entry: ResortNameHistory) -> Self {
        Self {
            name: entry.name,
            first_used: PartialDate::read_stored(entry.first_used_date, entry.first_used_precision),
        }
    }
}

impl From<ResortStatusHistory> for StatusHistoryEntry {
    fn from(entry: ResortStatusHistory) -> Self {
        Self {
            status: entry.status,
            began: PartialDate::read_stored(entry.began_date, entry.began_precision),
        }
    }
}

#[derive(Default)]
pub(crate) struct ResortDetails {
    pub names: Vec<NameHistoryEntry>,
    pub statuses: Vec<StatusHistoryEntry>,
    pub operators: Vec<OperatorHistoryEntry>,
}

impl ResortDetails {
    pub async fn load(ids: Vec<Uuid>) -> laravel::Result<HashMap<Uuid, Self>> {
        let mut details: HashMap<Uuid, Self> = HashMap::new();
        if ids.is_empty() {
            return Ok(details);
        }
        for entry in ResortNameHistory::query()
            .filter(ResortNameHistory::resort_id.is_in(ids.clone()))
            .order_by(ResortNameHistory::position)
            .get()
            .await?
        {
            details
                .entry(entry.resort_id)
                .or_default()
                .names
                .push(entry.into());
        }
        for entry in ResortStatusHistory::query()
            .filter(ResortStatusHistory::resort_id.is_in(ids.clone()))
            .order_by(ResortStatusHistory::position)
            .get()
            .await?
        {
            details
                .entry(entry.resort_id)
                .or_default()
                .statuses
                .push(entry.into());
        }
        for (id, entry) in read_operators(ids).await? {
            details.entry(id).or_default().operators.push(entry);
        }
        Ok(details)
    }
}
#[derive(Default)]
pub(crate) struct ResortFields {
    pub country: Option<Country>,
    pub names: Option<Vec<NameHistoryEntry>>,
    pub statuses: Option<Vec<StatusHistoryEntry>>,
    pub operators: Option<Vec<OperatorHistorySave>>,
}

#[derive(Debug)]
pub(crate) enum InvalidResortSave {
    EmptyNameHistory,
    BlankName(usize),
    ParksInAnotherCountry,
    UnknownOperator(usize),
}

impl std::fmt::Display for InvalidResortSave {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyNameHistory => {
                f.write_str("A Resort needs at least one name, the last being its current name")
            }
            Self::BlankName(index) => write!(f, "name_history[{index}].name must not be blank"),
            Self::ParksInAnotherCountry => {
                f.write_str("The Resort and its Parks must be in the same country.")
            }
            Self::UnknownOperator(index) => write!(
                f,
                "operator_history[{index}].operator is not an existing Operator"
            ),
        }
    }
}

pub(crate) enum ResortSave {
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
    Fields(ResortFields),
}

pub(crate) enum ResortSaveResult {
    Saved(Resort),
    Pending,
    NotFound,
    Stale,
    Unchanged,
    NotOnboarded,
    UnsupportedEdit,
    Banned,
    TermsOutdated,
    Invalid(InvalidResortSave),
}

impl Resort {
    // See ADR 0012, ADR 0018 and ADR 0024.
    pub(crate) async fn save_revision(
        target: Option<(Uuid, i64)>,
        contributor_id: i64,
        edit: ResortSave,
    ) -> laravel::Result<ResortSaveResult> {
        db::transaction(async move |_| {
            let author = User::query()
                .filter(User::id.eq(contributor_id))
                .filter(User::email.is_not_null() & User::terms_accepted_at.is_not_null())
                .shared_lock()
                .first()
                .await?;
            let Some(author) = author else {
                return Ok(ResortSaveResult::NotOnboarded);
            };
            if !author.has_completed_onboarding() {
                return Ok(ResortSaveResult::NotOnboarded);
            }
            // See ADR 0013.
            if author.banned_at.is_some() {
                return Ok(ResortSaveResult::Banned);
            }
            if author.needs_terms() {
                return Ok(ResortSaveResult::TermsOutdated);
            }

            let pending = author.review_passed_at.is_none();
            let resort = if let Some((id, version)) = target {
                let Some(resort) = Resort::query()
                    .filter(Resort::id.eq(id))
                    .lock_for_update()
                    .first()
                    .await?
                else {
                    return Ok(ResortSaveResult::NotFound);
                };
                if resort.version != version {
                    return Ok(ResortSaveResult::Stale);
                }
                Some(resort)
            } else {
                None
            };
            let id = resort
                .as_ref()
                .map_or_else(laravel::str::uuid7, |resort| resort.id);
            let before_names = if resort.is_some() {
                read_names(id).await?
            } else {
                Vec::new()
            };
            let before_statuses = if resort.is_some()
                && (matches!(&edit, ResortSave::ChangeStatus { .. })
                    || matches!(&edit, ResortSave::Fields(fields) if fields.statuses.is_some()))
            {
                read_statuses(id).await?
            } else {
                Vec::new()
            };
            let ResortFields {
                country,
                names,
                statuses,
                operators,
            } = match (resort.is_some(), edit) {
                (false, ResortSave::Create { name, country }) => ResortFields {
                    names: Some(vec![NameHistoryEntry {
                        name,
                        first_used: None,
                    }]),
                    country: Some(country),
                    ..ResortFields::default()
                },
                (_, ResortSave::Fields(fields)) => fields,
                (true, ResortSave::Rename { name, first_used }) => {
                    let mut names = before_names.clone();
                    names.push(NameHistoryEntry { name, first_used });
                    ResortFields {
                        names: Some(names),
                        ..ResortFields::default()
                    }
                }
                (true, ResortSave::CorrectName { name, first_used }) => {
                    let mut names = before_names.clone();
                    let Some(last) = names.last_mut() else {
                        return Ok(ResortSaveResult::Invalid(
                            InvalidResortSave::EmptyNameHistory,
                        ));
                    };
                    *last = NameHistoryEntry { name, first_used };
                    ResortFields {
                        names: Some(names),
                        ..ResortFields::default()
                    }
                }
                (true, ResortSave::ChangeCountry(country)) => ResortFields {
                    country: Some(country),
                    ..ResortFields::default()
                },
                (true, ResortSave::ChangeStatus { entry, replace }) => {
                    let mut statuses = before_statuses.clone();
                    if replace {
                        statuses.pop();
                    }
                    statuses.push(entry);
                    ResortFields {
                        statuses: Some(statuses),
                        ..ResortFields::default()
                    }
                }
                _ => return Ok(ResortSaveResult::UnsupportedEdit),
            };
            let name = if let Some(names) = &names {
                let Some(last) = names.last() else {
                    return Ok(ResortSaveResult::Invalid(
                        InvalidResortSave::EmptyNameHistory,
                    ));
                };
                if let Some(index) = names.iter().position(|entry| entry.name.trim().is_empty()) {
                    return Ok(ResortSaveResult::Invalid(InvalidResortSave::BlankName(
                        index,
                    )));
                }
                last.name.clone()
            } else if let Some(resort) = &resort {
                resort.name.clone()
            } else {
                return Ok(ResortSaveResult::Invalid(
                    InvalidResortSave::EmptyNameHistory,
                ));
            };
            let country = match (country, &resort) {
                (Some(country), _) => country.to_string(),
                (None, Some(resort)) => resort.country.clone(),
                (None, None) => return Ok(ResortSaveResult::UnsupportedEdit),
            };
            if !countries_match(id, &country).await? {
                return Ok(ResortSaveResult::Invalid(
                    InvalidResortSave::ParksInAnotherCountry,
                ));
            }
            let (before_operators, operators) = if let Some(wanted) = operators {
                let before = if resort.is_some() {
                    resort_operators(id).await?
                } else {
                    Vec::new()
                };
                let entries = match resolve_operators(wanted).await? {
                    Ok(entries) => entries,
                    Err(index) => {
                        return Ok(ResortSaveResult::Invalid(
                            InvalidResortSave::UnknownOperator(index),
                        ));
                    }
                };
                (before, Some(entries))
            } else {
                (Vec::new(), None)
            };
            let changes = ResortChanges {
                name: FieldChange::between(resort.as_ref().map(|resort| &resort.name), &name),
                country: FieldChange::between(
                    resort.as_ref().map(|resort| &resort.country),
                    &country,
                ),
                name_history: names
                    .as_ref()
                    .and_then(|names| HistoryChange::between(&before_names, names)),
                status_history: statuses
                    .as_ref()
                    .and_then(|statuses| HistoryChange::between(&before_statuses, statuses)),
                operator_history: operators
                    .as_ref()
                    .and_then(|operators| HistoryChange::between(&before_operators, operators)),
            };
            if changes.is_empty() {
                return Ok(ResortSaveResult::Unchanged);
            }
            let names = names.filter(|_| changes.name_history.is_some());
            let statuses = statuses.filter(|_| changes.status_history.is_some());
            let operators = operators.filter(|_| changes.operator_history.is_some());
            // See ADR 0012.
            let Value::Object(changes) = serde_json::to_value(changes)? else {
                unreachable!("Resort Changes serialize as an object");
            };
            create!(Revision {
                record_type: RecordType::Resort,
                record_id: id,
                contributor_id,
                changes: Json(changes),
                schema_version: ResortChanges::SCHEMA_VERSION,
                accepted_at: (!pending).then(laravel::now),
            })
            .await?;
            if pending {
                return Ok(ResortSaveResult::Pending);
            }

            let resort =
                Self::write_revision(id, resort, name, country, names, statuses, operators).await?;
            Ok(ResortSaveResult::Saved(resort))
        })
        .await
    }

    async fn write_revision(
        id: Uuid,
        resort: Option<Resort>,
        name: String,
        country: String,
        names: Option<Vec<NameHistoryEntry>>,
        statuses: Option<Vec<StatusHistoryEntry>>,
        operators: Option<Vec<OperatorHistoryEntry>>,
    ) -> laravel::Result<Resort> {
        let resort = if let Some(mut resort) = resort {
            let version = resort.version + 1;
            update!(resort {
                name,
                country,
                version
            })
            .await?;
            resort
        } else {
            create!(Resort { id, name, country }).await?
        };
        if let Some(names) = names {
            ResortNameHistory::query()
                .filter(ResortNameHistory::resort_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in names.into_iter().enumerate() {
                let (first_used_date, first_used_precision) =
                    entry.first_used.map(PartialDate::to_stored).unzip();
                create!(ResortNameHistory {
                    resort_id: id,
                    position: position as i32,
                    name: entry.name,
                    first_used_date,
                    first_used_precision,
                })
                .await?;
            }
        }
        if let Some(statuses) = statuses {
            ResortStatusHistory::query()
                .filter(ResortStatusHistory::resort_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in statuses.into_iter().enumerate() {
                let (began_date, began_precision) = entry.began.map(PartialDate::to_stored).unzip();
                create!(ResortStatusHistory {
                    resort_id: id,
                    position: position as i32,
                    status: entry.status,
                    began_date,
                    began_precision,
                })
                .await?;
            }
        }
        if let Some(operators) = operators {
            ResortOperatorHistory::query()
                .filter(ResortOperatorHistory::resort_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in operators.into_iter().enumerate() {
                let (took_over_date, took_over_precision) =
                    entry.took_over.map(PartialDate::to_stored).unzip();
                create!(ResortOperatorHistory {
                    resort_id: id,
                    position: position as i32,
                    operator_id: entry.operator.id,
                    took_over_date,
                    took_over_precision,
                })
                .await?;
            }
        }
        RecordType::Resort.record_change(id).await?;
        Ok(resort)
    }
}

async fn countries_match(id: Uuid, country: &str) -> laravel::Result<bool> {
    Ok(!Park::query()
        .filter(Park::resort_id.eq(id) & Park::country.ne(country))
        .exists()
        .await?)
}

async fn read_names(id: Uuid) -> laravel::Result<Vec<NameHistoryEntry>> {
    Ok(ResortNameHistory::query()
        .filter(ResortNameHistory::resort_id.eq(id))
        .order_by(ResortNameHistory::position)
        .get()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

async fn read_statuses(id: Uuid) -> laravel::Result<Vec<StatusHistoryEntry>> {
    Ok(ResortStatusHistory::query()
        .filter(ResortStatusHistory::resort_id.eq(id))
        .order_by(ResortStatusHistory::position)
        .get()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

async fn read_operators(ids: Vec<Uuid>) -> laravel::Result<Vec<(Uuid, OperatorHistoryEntry)>> {
    let entries = ResortOperatorHistory::query()
        .filter(ResortOperatorHistory::resort_id.is_in(ids))
        .order_by(ResortOperatorHistory::position)
        .get()
        .await?;
    name_operators(
        entries
            .into_iter()
            .map(|entry| {
                (
                    entry.resort_id,
                    OperatorHistorySave {
                        operator: entry.operator_id,
                        took_over: PartialDate::read_stored(
                            entry.took_over_date,
                            entry.took_over_precision,
                        ),
                    },
                )
            })
            .collect(),
    )
    .await
}

async fn resort_operators(id: Uuid) -> laravel::Result<Vec<OperatorHistoryEntry>> {
    Ok(read_operators(vec![id])
        .await?
        .into_iter()
        .map(|(_, entry)| entry)
        .collect())
}

pub(super) struct ResortRevisionRecord;

struct LockedResort(Option<Resort>);

struct CurrentResort {
    resort: Resort,
    details: ResortDetails,
}

// See ADR 0012.
impl RevisionRecord for ResortRevisionRecord {
    fn label(&self) -> &'static str {
        "Resort"
    }

    fn key(&self) -> &'static str {
        "resort"
    }

    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription> {
        let changes = ResortChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(RevisionDescription {
            creation: changes.is_creation(),
            changes: serde_json::to_value(&changes)?,
            proposed_name: changes.name.and_then(|name| name.to),
        })
    }

    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>> {
        Box::pin(async move {
            let resort = Resort::query()
                .filter(Resort::id.eq(id))
                .lock_for_update()
                .first()
                .await?;
            Ok(Box::new(LockedResort(resort)) as Box<dyn LockedRecord>)
        })
    }

    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()> {
        Box::pin(async move {
            if Park::query()
                .filter(Park::resort_id.eq(id))
                .exists()
                .await?
            {
                laravel::validation::invalid!(
                    revision => "This Resort still has Parks. Clear their Resort before removing it."
                );
            }
            if Hotel::query()
                .filter(Hotel::resort_id.eq(id))
                .exists()
                .await?
            {
                laravel::validation::invalid!(
                    revision => "This Resort still has Hotels. Remove them before removing the Resort."
                );
            }
            if District::query()
                .filter(District::resort_id.eq(id))
                .exists()
                .await?
            {
                laravel::validation::invalid!(
                    revision => "This Resort still has Districts. Remove them before removing the Resort."
                );
            }
            Resort::query().filter(Resort::id.eq(id)).delete().await?;
            Ok(())
        })
    }

    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>> {
        Box::pin(async move {
            Ok(Resort::query()
                .find_many(ids)
                .await?
                .into_iter()
                .map(|resort| (resort.id, resort.name))
                .collect())
        })
    }

    fn current(
        &self,
        ids: HashSet<Uuid>,
    ) -> RecordQuery<'_, HashMap<Uuid, Box<dyn CurrentRecord>>> {
        Box::pin(async move {
            let resorts = Resort::query().find_many(ids).await?;
            let mut details =
                ResortDetails::load(resorts.iter().map(|resort| resort.id).collect()).await?;
            Ok(resorts
                .into_iter()
                .map(|resort| {
                    let id = resort.id;
                    let details = details.remove(&id).unwrap_or_default();
                    (
                        id,
                        Box::new(CurrentResort { resort, details }) as Box<dyn CurrentRecord>,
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
        let changes = ResortChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(preview_skipped(
            revision,
            &changes,
            None,
            &ResortDetails::default(),
            since,
        ))
    }
}

impl CurrentRecord for CurrentResort {
    fn name(&self) -> &str {
        &self.resort.name
    }

    fn resource(&self) -> laravel::Result<Value> {
        Ok(serde_json::to_value(ResortResource::from_resort(
            &self.resort,
            &self.details,
        ))?)
    }

    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>> {
        let changes = ResortChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(preview_skipped(
            revision,
            &changes,
            Some(&self.resort),
            &self.details,
            since,
        ))
    }
}

impl LockedRecord for LockedResort {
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
            let changes = ResortChanges::decode(revision.schema_version, &revision.changes.0)?;
            apply_revision(revision, &changes, self.0, since, direction).await
        })
    }
}

fn preview_skipped(
    revision: &Revision,
    changes: &ResortChanges,
    resort: Option<&Resort>,
    details: &ResortDetails,
    since: &[String],
) -> Vec<String> {
    let direction = if revision.state == RevisionState::Accepted {
        Direction::Undo
    } else {
        Direction::Apply
    };
    plan_revision(revision, changes, resort, details, since, direction).skipped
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

struct RevisionPlan {
    name: Option<String>,
    country: Option<String>,
    names: Option<Vec<NameHistoryEntry>>,
    statuses: Option<Vec<StatusHistoryEntry>>,
    operators: Option<Vec<OperatorHistoryEntry>>,
    skipped: Vec<String>,
}

async fn apply_revision(
    revision: &Revision,
    changes: &ResortChanges,
    resort: Option<Resort>,
    since: &[String],
    direction: Direction,
) -> laravel::Result<Vec<String>> {
    let id = revision.record_id;
    let mut details = ResortDetails::default();
    if changes.name_history.is_some() {
        details.names = read_names(id).await?;
    }
    if changes.status_history.is_some() {
        details.statuses = read_statuses(id).await?;
    }
    if changes.operator_history.is_some() {
        details.operators = resort_operators(id).await?;
    }
    let RevisionPlan {
        name,
        mut country,
        names,
        statuses,
        mut operators,
        mut skipped,
    } = plan_revision(
        revision,
        changes,
        resort.as_ref(),
        &details,
        since,
        direction,
    );
    if let Some(code) = &country
        && !countries_match(id, code).await?
    {
        if direction == Direction::Undo {
            country = None;
            skipped.push("country".to_owned());
        } else {
            laravel::validation::invalid!(
                revision => "The Resort and its Parks must be in the same country."
            );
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
        || names.is_some()
        || statuses.is_some()
        || operators.is_some()
    {
        let name = name
            .or_else(|| resort.as_ref().map(|resort| resort.name.clone()))
            .ok_or_else(|| laravel::Error::msg("A Resort needs a name"))?;
        let country = country
            .or_else(|| resort.as_ref().map(|resort| resort.country.clone()))
            .ok_or_else(|| laravel::Error::msg("A Resort needs a country"))?;
        Resort::write_revision(id, resort, name, country, names, statuses, operators).await?;
    }
    Ok(skipped)
}

// See ADR 0012 and ADR 0018.
fn plan_revision(
    revision: &Revision,
    changes: &ResortChanges,
    resort: Option<&Resort>,
    details: &ResortDetails,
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
        .and_then(|change| field_value(change, resort.map(|resort| &resort.name), undo));
    let country = changes
        .country
        .as_ref()
        .filter(|_| eligible("country"))
        .and_then(|change| field_value(change, resort.map(|resort| &resort.country), undo));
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
        (
            "operator_history",
            changes.operator_history.is_some(),
            operators.is_some(),
        ),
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
        names,
        statuses,
        operators,
        skipped,
    }
}
