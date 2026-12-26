//! Operator and Name History models. See ADR 0024.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::http::resources::operator::OperatorResource;
use crate::models::{
    Country, DatePrecision, Park, ParkOperatorHistory, PartialDate, Resort, ResortOperatorHistory,
    User,
};

use super::revision::{
    CurrentRecord, Direction, FieldChange, HistoryChange, LockedRecord, NameHistoryChange,
    NameHistoryEntry, RecordQuery, RecordType, Revision, RevisionDescription, RevisionRecord,
};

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

impl OperatorHistorySave {
    fn named(self, name: &str) -> OperatorHistoryEntry {
        OperatorHistoryEntry {
            operator: OperatorRef {
                id: self.operator,
                name: name.to_owned(),
            },
            took_over: self.took_over,
        }
    }
}

/// Each entry with its Operator's current name, beside its record's ID, in the order given.
pub(super) async fn name_operators(
    entries: Vec<(Uuid, OperatorHistorySave)>,
) -> laravel::Result<Vec<(Uuid, OperatorHistoryEntry)>> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let ids: HashSet<_> = entries.iter().map(|(_, entry)| entry.operator).collect();
    let names: HashMap<_, _> = Operator::query()
        .find_many(ids)
        .await?
        .into_iter()
        .map(|operator| (operator.id, operator.name))
        .collect();
    Ok(entries
        .into_iter()
        .filter_map(|(id, entry)| {
            let name = names.get(&entry.operator)?;
            Some((id, entry.named(name)))
        })
        .collect())
}

/// The names of those of `ids` that exist, held so none is Removed before the save ends.
pub(super) async fn lock_operators(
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

pub(super) async fn resolve_operators(
    wanted: Vec<OperatorHistorySave>,
) -> laravel::Result<Result<Vec<OperatorHistoryEntry>, usize>> {
    let locked = lock_operators(wanted.iter().map(|entry| entry.operator)).await?;
    Ok(wanted
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let name = locked.get(&entry.operator).ok_or(index)?;
            Ok(entry.named(name))
        })
        .collect())
}

#[model]
pub struct Operator {
    pub id: Uuid,
    pub name: String,
    pub country: Option<String>,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct OperatorNameHistory {
    pub id: i64,
    pub operator_id: Uuid,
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
        for entry in OperatorNameHistory::query()
            .filter(OperatorNameHistory::operator_id.is_in(ids))
            .order_by(OperatorNameHistory::position)
            .get()
            .await?
        {
            names
                .entry(entry.operator_id)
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
struct OperatorChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    country: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_history: Option<NameHistoryChange>,
}

impl OperatorChanges {
    const SCHEMA_VERSION: i32 = 1;

    fn decode(revision: &Revision) -> laravel::Result<Self> {
        if revision.schema_version != Self::SCHEMA_VERSION {
            return Err(laravel::abort_with(
                409,
                format!(
                    "Unsupported Operator Revision schema version {}",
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

pub enum OperatorSave {
    Create {
        names: Vec<NameHistoryEntry>,
        country: Option<Country>,
    },
    Rename(NameHistoryEntry),
    CorrectName(NameHistoryEntry),
    NameHistory(Vec<NameHistoryEntry>),
    Country(Option<Country>),
}

pub enum OperatorSaveResult {
    Saved(Operator),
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

impl Operator {
    // See ADR 0012 and ADR 0024.
    pub async fn save_revision(
        target: Option<(Uuid, i64)>,
        contributor_id: i64,
        edit: OperatorSave,
    ) -> laravel::Result<OperatorSaveResult> {
        use OperatorSaveResult::*;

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
            let operator = if let Some((id, version)) = target {
                let Some(operator) = lock_row(id).await? else {
                    return Ok(NotFound);
                };
                if operator.version != version {
                    return Ok(Stale);
                }
                Some(operator)
            } else {
                None
            };
            let id = operator
                .as_ref()
                .map_or_else(laravel::str::uuid7, |record| record.id);
            let before_names = if operator.is_some() {
                read_names(id).await?
            } else {
                Vec::new()
            };
            let before_name = operator.as_ref().map(|record| &record.name);
            let before_country = operator.as_ref().and_then(|record| record.country.clone());
            let (names, country) = match (edit, operator.is_some()) {
                (OperatorSave::Create { names, country }, false) => {
                    (names, country.map(|code| code.to_string()))
                }
                (OperatorSave::Rename(entry), true) => {
                    let mut names = before_names.clone();
                    names.push(entry);
                    (names, before_country.clone())
                }
                (OperatorSave::CorrectName(entry), true) => {
                    let mut names = before_names.clone();
                    let Some(last) = names.last_mut() else {
                        return Ok(EmptyNameHistory);
                    };
                    *last = entry;
                    (names, before_country.clone())
                }
                (OperatorSave::NameHistory(names), true) => (names, before_country.clone()),
                (OperatorSave::Country(country), true) => {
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
            let changes = OperatorChanges {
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
                record_type: RecordType::Operator,
                record_id: id,
                contributor_id,
                changes: Json(Map::deserialize(serde_json::to_value(changes)?)?),
                schema_version: OperatorChanges::SCHEMA_VERSION,
                accepted_at: (!pending).then(laravel::now),
            })
            .await?;
            if pending {
                return Ok(Pending);
            }
            Ok(Saved(
                Self::write_revision(id, operator, name, country, history).await?,
            ))
        })
        .await
    }

    async fn write_revision(
        id: Uuid,
        operator: Option<Self>,
        name: String,
        country: Option<String>,
        names: Option<Vec<NameHistoryEntry>>,
    ) -> laravel::Result<Self> {
        let operator = if let Some(mut operator) = operator {
            let version = operator.version + 1;
            update!(operator {
                name,
                country,
                version
            })
            .await?;
            operator
        } else {
            create!(Operator { id, name, country }).await?
        };
        if let Some(names) = names {
            OperatorNameHistory::query()
                .filter(OperatorNameHistory::operator_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in names.into_iter().enumerate() {
                let (first_used_date, first_used_precision) =
                    entry.first_used.map(PartialDate::to_stored).unzip();
                create!(OperatorNameHistory {
                    operator_id: id,
                    position: position as i32,
                    name: entry.name,
                    first_used_date,
                    first_used_precision,
                })
                .await?;
            }
        }
        RecordType::Operator.record_change(id).await?;
        Ok(operator)
    }
}

async fn lock_row(id: Uuid) -> laravel::Result<Option<Operator>> {
    Operator::query()
        .filter(Operator::id.eq(id))
        .lock_for_update()
        .first()
        .await
}

pub(super) struct OperatorRevisionRecord;

struct LockedOperator(Option<Operator>);

struct CurrentOperator {
    operator: Operator,
    names: Vec<NameHistoryEntry>,
}

// See ADR 0012.
impl RevisionRecord for OperatorRevisionRecord {
    fn label(&self) -> &'static str {
        "Operator"
    }

    fn key(&self) -> &'static str {
        "operator"
    }

    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription> {
        let changes = OperatorChanges::decode(revision)?;
        Ok(RevisionDescription {
            creation: changes.is_creation(),
            changes: serde_json::to_value(&changes)?,
            proposed_name: changes.name.and_then(|name| name.to),
        })
    }

    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>> {
        Box::pin(async move {
            Ok(Box::new(LockedOperator(lock_row(id).await?)) as Box<dyn LockedRecord>)
        })
    }

    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()> {
        Box::pin(async move {
            let parks = Park::query()
                .filter(
                    Park::id.is_in(
                        ParkOperatorHistory::query()
                            .filter(ParkOperatorHistory::operator_id.eq(id))
                            .get()
                            .await?
                            .into_iter()
                            .map(|entry| entry.park_id)
                            .collect::<Vec<_>>(),
                    ),
                )
                .order_by(Park::name)
                .order_by(Park::id)
                .get()
                .await?;
            if !parks.is_empty() {
                let names = parks
                    .iter()
                    .map(|park| park.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                laravel::validation::invalid!(
                    revision => format!(
                        "These Parks still name this Operator in their Operator History: {names}. Take it out of their Operator History first."
                    )
                );
            }
            let resorts = Resort::query()
                .filter(
                    Resort::id.is_in(
                        ResortOperatorHistory::query()
                            .filter(ResortOperatorHistory::operator_id.eq(id))
                            .get()
                            .await?
                            .into_iter()
                            .map(|entry| entry.resort_id)
                            .collect::<Vec<_>>(),
                    ),
                )
                .order_by(Resort::name)
                .order_by(Resort::id)
                .get()
                .await?;
            if !resorts.is_empty() {
                let names = resorts
                    .iter()
                    .map(|resort| resort.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                laravel::validation::invalid!(
                    revision => format!(
                        "These Resorts still name this Operator in their Operator History: {names}. Take it out of their Operator History first."
                    )
                );
            }
            Operator::query()
                .filter(Operator::id.eq(id))
                .delete()
                .await?;
            Ok(())
        })
    }

    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>> {
        Box::pin(async move {
            Ok(Operator::query()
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
            let records = Operator::query().find_many(ids).await?;
            let mut names = load_names(records.iter().map(|record| record.id).collect()).await?;
            Ok(records
                .into_iter()
                .map(|operator| {
                    let id = operator.id;
                    let names = names.remove(&id).unwrap_or_default();
                    (
                        id,
                        Box::new(CurrentOperator { operator, names }) as Box<dyn CurrentRecord>,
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

impl CurrentRecord for CurrentOperator {
    fn name(&self) -> &str {
        &self.operator.name
    }

    fn resource(&self) -> laravel::Result<Value> {
        Ok(serde_json::to_value(OperatorResource::from_operator(
            &self.operator,
            &self.names,
        ))?)
    }

    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>> {
        Ok(plan_revision(
            revision,
            Some(&self.operator),
            &self.names,
            since,
            Direction::Apply,
        )?
        .skipped)
    }
}

impl LockedRecord for LockedOperator {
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
                    .ok_or_else(|| laravel::Error::msg("An Operator needs a name"))?;
                let country = plan
                    .country
                    .unwrap_or_else(|| self.0.as_ref().and_then(|record| record.country.clone()));
                Operator::write_revision(id, self.0, name, country, plan.names).await?;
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
    operator: Option<&Operator>,
    before_names: &[NameHistoryEntry],
    since: &[String],
    direction: Direction,
) -> laravel::Result<RevisionPlan> {
    let changes = OperatorChanges::decode(revision)?;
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
        .and_then(|change| value("name", change, operator.map(|record| &record.name)))
        .flatten();
    let country = changes.country.as_ref().and_then(|change| {
        value(
            "country",
            change,
            operator.and_then(|record| record.country.as_ref()),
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
