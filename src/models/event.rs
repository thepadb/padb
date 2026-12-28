//! Event, Name History and Occurrence models. See ADR 0024.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::http::resources::event::{EventResource, park_names};
use crate::models::{DatePrecision, PartialDate, User};

use super::occurrence_member::{
    MemberRef, OccurrenceMemberEntry, check_members, load_members, write_members,
};
use super::placed::{NamedRef, check_park_exists, lock_park};
use super::revision::{
    CurrentRecord, Direction, FieldChange, HistoryChange, LockedRecord, NameHistoryChange,
    NameHistoryEntry, RecordQuery, RecordType, Revision, RevisionDescription, RevisionRecord,
    planned, planned_ref,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Halloween,
    Christmas,
    Easter,
    Spring,
    Summer,
    Autumn,
    Winter,
}

#[model]
pub struct Event {
    pub id: Uuid,
    pub name: String,
    pub park_id: Uuid,
    pub season: Season,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct EventName {
    pub id: i64,
    pub event_id: Uuid,
    pub position: i32,
    pub name: String,
    pub first_used_date: Option<Date>,
    pub first_used_precision: Option<DatePrecision>,
}

#[model]
pub struct Occurrence {
    pub id: Uuid,
    pub event_id: Uuid,
    pub position: i32,
    pub start_date: Date,
    pub start_precision: DatePrecision,
    pub end_date: Option<Date>,
    pub end_precision: Option<DatePrecision>,
}

/// An Occurrence as saved and as a Revision recorded it. See ADR 0012.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OccurrenceEntry {
    pub id: Uuid,
    pub start: PartialDate,
    pub end: Option<PartialDate>,
    /// By kind then ID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<OccurrenceMemberEntry>,
}

/// An Occurrence as sent to be saved: one of the Event's, with its ID, or a new one, without.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OccurrenceSave {
    pub id: Option<Uuid>,
    pub start: Option<PartialDate>,
    pub end: Option<PartialDate>,
    #[serde(default)]
    pub members: Vec<MemberRef>,
}

pub(crate) async fn load_occurrences(
    ids: Vec<Uuid>,
) -> laravel::Result<HashMap<Uuid, Vec<OccurrenceEntry>>> {
    let mut occurrences = HashMap::<_, Vec<_>>::new();
    if !ids.is_empty() {
        let rows = Occurrence::query()
            .filter(Occurrence::event_id.is_in(ids))
            .order_by(Occurrence::position)
            .get()
            .await?;
        let mut members = load_members(rows.iter().map(|row| row.id).collect()).await?;
        for row in rows {
            let start = PartialDate::from_stored(row.start_date, row.start_precision)
                .ok_or_else(|| laravel::Error::msg("An Occurrence needs a start"))?;
            occurrences
                .entry(row.event_id)
                .or_default()
                .push(OccurrenceEntry {
                    id: row.id,
                    start,
                    end: PartialDate::read_stored(row.end_date, row.end_precision),
                    members: members.remove(&row.id).unwrap_or_default(),
                });
        }
    }
    Ok(occurrences)
}

async fn read_occurrences(id: Uuid) -> laravel::Result<Vec<OccurrenceEntry>> {
    Ok(load_occurrences(vec![id])
        .await?
        .remove(&id)
        .unwrap_or_default())
}

/// The entries `wanted` saves over `current`, giving new ones their IDs, or why they're refused.
async fn occurrence_entries(
    park: Uuid,
    current: &[OccurrenceEntry],
    wanted: Vec<OccurrenceSave>,
) -> laravel::Result<Result<Vec<OccurrenceEntry>, EventSaveResult>> {
    let mut unused: HashSet<Uuid> = current.iter().map(|entry| entry.id).collect();
    let mut entries = Vec::with_capacity(wanted.len());
    for (index, entry) in wanted.into_iter().enumerate() {
        let id = match entry.id {
            Some(id) if unused.remove(&id) => id,
            Some(_) => return Ok(Err(EventSaveResult::UnknownOccurrence(index))),
            None => laravel::str::uuid7(),
        };
        let Some(start) = entry.start else {
            return Ok(Err(EventSaveResult::MissingStart(index)));
        };
        // See ADR 0010.
        if entry.end.is_some_and(|end| end.is_before(start)) {
            return Ok(Err(EventSaveResult::EndBeforeStart(index)));
        }
        let members = match check_members(park, entry.members).await? {
            Ok(members) => members,
            Err(reason) => return Ok(Err(EventSaveResult::RefusedMember(index, reason))),
        };
        entries.push(OccurrenceEntry {
            id,
            start,
            end: entry.end,
            members,
        });
    }
    Ok(Ok(entries))
}

// Updated by ID, so each keeps its own. See ADR 0012.
async fn write_occurrences(event_id: Uuid, entries: Vec<OccurrenceEntry>) -> laravel::Result<()> {
    let mut current: HashMap<_, _> = Occurrence::query()
        .filter(Occurrence::event_id.eq(event_id))
        .get()
        .await?
        .into_iter()
        .map(|row| (row.id, row))
        .collect();
    let kept: HashSet<_> = entries.iter().map(|entry| entry.id).collect();
    let removed: Vec<_> = current
        .keys()
        .copied()
        .filter(|id| !kept.contains(id))
        .collect();
    if !removed.is_empty() {
        Occurrence::query()
            .filter(Occurrence::id.is_in(removed))
            .delete()
            .await?;
    }
    let mut members = Vec::with_capacity(entries.len());
    for (position, entry) in entries.into_iter().enumerate() {
        members.push((entry.id, entry.members));
        let position = position as i32;
        let (start_date, start_precision) = entry.start.to_stored();
        let (end_date, end_precision) = entry.end.map(PartialDate::to_stored).unzip();
        if let Some(mut row) = current.remove(&entry.id) {
            update!(row {
                position,
                start_date,
                start_precision,
                end_date,
                end_precision
            })
            .await?;
        } else {
            create!(Occurrence {
                id: entry.id,
                event_id,
                position,
                start_date,
                start_precision,
                end_date,
                end_precision,
            })
            .await?;
        }
    }
    write_members(members).await
}

pub(crate) async fn load_names(
    ids: Vec<Uuid>,
) -> laravel::Result<HashMap<Uuid, Vec<NameHistoryEntry>>> {
    let mut names = HashMap::<_, Vec<_>>::new();
    if !ids.is_empty() {
        for entry in EventName::query()
            .filter(EventName::event_id.is_in(ids))
            .order_by(EventName::position)
            .get()
            .await?
        {
            names
                .entry(entry.event_id)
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
struct EventChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    park: Option<FieldChange<NamedRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    season: Option<FieldChange<Season>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_history: Option<NameHistoryChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    occurrences: Option<HistoryChange<OccurrenceEntry>>,
}

impl EventChanges {
    const SCHEMA_VERSION: i32 = 1;

    fn decode(revision: &Revision) -> laravel::Result<Self> {
        if revision.schema_version != Self::SCHEMA_VERSION {
            return Err(laravel::abort_with(
                409,
                format!(
                    "Unsupported Event Revision schema version {}",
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

pub enum EventSave {
    Create {
        names: Vec<NameHistoryEntry>,
        park_id: Uuid,
        season: Season,
        occurrences: Vec<OccurrenceSave>,
    },
    Occurrences(Vec<OccurrenceSave>),
    Rename(NameHistoryEntry),
    CorrectName(NameHistoryEntry),
    NameHistory(Vec<NameHistoryEntry>),
    Details {
        park_id: Option<Uuid>,
        season: Season,
    },
}

pub enum EventSaveResult {
    Saved(Event),
    Pending,
    NotFound,
    Stale,
    Unchanged,
    NotOnboarded,
    Banned,
    TermsOutdated,
    UnsupportedEdit,
    UnknownPark,
    FixedPark,
    EmptyNameHistory,
    BlankName(usize),
    UnknownOccurrence(usize),
    MissingStart(usize),
    EndBeforeStart(usize),
    RefusedMember(usize, String),
}

impl Event {
    pub(super) async fn names_at_park(id: Uuid) -> laravel::Result<Vec<String>> {
        Ok(Self::query()
            .filter(Self::park_id.eq(id))
            .order_by(Self::name)
            .order_by(Self::id)
            .get()
            .await?
            .into_iter()
            .map(|event| event.name)
            .collect())
    }

    // See ADR 0012 and ADR 0024.
    pub async fn save_revision(
        target: Option<(Uuid, i64)>,
        contributor_id: i64,
        edit: EventSave,
    ) -> laravel::Result<EventSaveResult> {
        use EventSaveResult::*;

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
            let event = if let Some((id, version)) = target {
                let Some(event) = lock_row(id).await? else {
                    return Ok(NotFound);
                };
                if event.version != version {
                    return Ok(Stale);
                }
                Some(event)
            } else {
                None
            };
            let id = event
                .as_ref()
                .map_or_else(laravel::str::uuid7, |record| record.id);
            let before_names = if event.is_some() {
                read_names(id).await?
            } else {
                Vec::new()
            };
            let before_name = event.as_ref().map(|record| &record.name);
            let before_occurrences = if event.is_some() {
                read_occurrences(id).await?
            } else {
                Vec::new()
            };
            let mut occurrences = None;
            let (names, park_id, season) = match (edit, event.as_ref()) {
                (
                    EventSave::Create {
                        names,
                        park_id,
                        season,
                        occurrences: wanted,
                    },
                    None,
                ) => {
                    occurrences = Some(wanted);
                    (names, park_id, season)
                }
                (EventSave::Occurrences(wanted), Some(event)) => {
                    occurrences = Some(wanted);
                    (before_names.clone(), event.park_id, event.season)
                }
                (EventSave::Rename(entry), Some(event)) => {
                    let mut names = before_names.clone();
                    names.push(entry);
                    (names, event.park_id, event.season)
                }
                (EventSave::CorrectName(entry), Some(event)) => {
                    let mut names = before_names.clone();
                    let Some(last) = names.last_mut() else {
                        return Ok(EmptyNameHistory);
                    };
                    *last = entry;
                    (names, event.park_id, event.season)
                }
                (EventSave::NameHistory(names), Some(event)) => {
                    (names, event.park_id, event.season)
                }
                (EventSave::Details { park_id, season }, Some(event)) => {
                    if park_id.is_some_and(|id| id != event.park_id) {
                        return Ok(FixedPark);
                    }
                    (before_names.clone(), event.park_id, season)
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
            let occurrences = match occurrences {
                Some(wanted) => {
                    match occurrence_entries(park_id, &before_occurrences, wanted).await? {
                        Ok(entries) => Some(entries),
                        Err(refusal) => return Ok(refusal),
                    }
                }
                None => None,
            };
            let park = if event.is_none() {
                let Some(park) = lock_park(park_id).await? else {
                    return Ok(UnknownPark);
                };
                FieldChange::between(
                    None,
                    &NamedRef {
                        id: park.id,
                        name: park.name,
                    },
                )
            } else {
                None
            };
            let changes = EventChanges {
                name: FieldChange::between(before_name, &name),
                park,
                season: FieldChange::between(event.as_ref().map(|record| &record.season), &season),
                name_history: HistoryChange::between(&before_names, &names),
                occurrences: occurrences
                    .as_ref()
                    .and_then(|entries| HistoryChange::between(&before_occurrences, entries)),
            };
            if changes.name.is_none()
                && changes.park.is_none()
                && changes.season.is_none()
                && changes.name_history.is_none()
                && changes.occurrences.is_none()
            {
                return Ok(Unchanged);
            }
            let history = changes.name_history.is_some().then_some(names);
            let occurrences = occurrences.filter(|_| changes.occurrences.is_some());
            create!(Revision {
                id: laravel::str::uuid7(),
                record_type: RecordType::Event,
                record_id: id,
                contributor_id,
                changes: Json(Map::deserialize(serde_json::to_value(changes)?)?),
                schema_version: EventChanges::SCHEMA_VERSION,
                accepted_at: (!pending).then(laravel::now),
            })
            .await?;
            if pending {
                return Ok(Pending);
            }
            let event =
                Self::write_revision(id, event, name, park_id, season, history, occurrences)
                    .await?;
            Ok(Saved(event))
        })
        .await
    }

    async fn write_revision(
        id: Uuid,
        event: Option<Self>,
        name: String,
        park_id: Uuid,
        season: Season,
        names: Option<Vec<NameHistoryEntry>>,
        occurrences: Option<Vec<OccurrenceEntry>>,
    ) -> laravel::Result<Self> {
        let event = if let Some(mut event) = event {
            let version = event.version + 1;
            update!(event {
                name,
                season,
                version
            })
            .await?;
            event
        } else {
            create!(Event {
                id,
                name,
                park_id,
                season
            })
            .await?
        };
        if let Some(names) = names {
            EventName::query()
                .filter(EventName::event_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in names.into_iter().enumerate() {
                let (first_used_date, first_used_precision) =
                    entry.first_used.map(PartialDate::to_stored).unzip();
                create!(EventName {
                    event_id: id,
                    position: position as i32,
                    name: entry.name,
                    first_used_date,
                    first_used_precision,
                })
                .await?;
            }
        }
        if let Some(occurrences) = occurrences {
            write_occurrences(id, occurrences).await?;
        }
        RecordType::Event.record_change(id).await?;
        Ok(event)
    }
}

async fn lock_row(id: Uuid) -> laravel::Result<Option<Event>> {
    Event::query()
        .filter(Event::id.eq(id))
        .lock_for_update()
        .first()
        .await
}

pub(super) struct EventRevisionRecord;

struct LockedEvent(Option<Event>);

struct CurrentEvent {
    event: Event,
    park_name: String,
    names: Vec<NameHistoryEntry>,
    occurrences: Vec<OccurrenceEntry>,
}

// See ADR 0012.
impl RevisionRecord for EventRevisionRecord {
    fn label(&self) -> &'static str {
        "Event"
    }

    fn key(&self) -> &'static str {
        "event"
    }

    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription> {
        let changes = EventChanges::decode(revision)?;
        Ok(RevisionDescription {
            creation: changes.is_creation(),
            changes: serde_json::to_value(&changes)?,
            proposed_name: changes.name.and_then(|name| name.to),
        })
    }

    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>> {
        Box::pin(
            async move { Ok(Box::new(LockedEvent(lock_row(id).await?)) as Box<dyn LockedRecord>) },
        )
    }

    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()> {
        Box::pin(async move {
            Event::query().filter(Event::id.eq(id)).delete().await?;
            Ok(())
        })
    }

    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>> {
        Box::pin(async move {
            Ok(Event::query()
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
            let records = Event::query().find_many(ids).await?;
            let parks = park_names(&records).await?;
            let mut names = load_names(records.iter().map(|record| record.id).collect()).await?;
            let mut occurrences =
                load_occurrences(records.iter().map(|record| record.id).collect()).await?;
            Ok(records
                .into_iter()
                .map(|event| {
                    let id = event.id;
                    let park_name = parks.get(&event.park_id).cloned().unwrap_or_default();
                    let names = names.remove(&id).unwrap_or_default();
                    let occurrences = occurrences.remove(&id).unwrap_or_default();
                    (
                        id,
                        Box::new(CurrentEvent {
                            event,
                            park_name,
                            names,
                            occurrences,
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
        Ok(plan_revision(revision, None, &[], &[], since, Direction::Apply)?.skipped)
    }
}

impl CurrentRecord for CurrentEvent {
    fn name(&self) -> &str {
        &self.event.name
    }

    fn resource(&self) -> laravel::Result<Value> {
        Ok(serde_json::to_value(EventResource::from_event(
            &self.event,
            &self.park_name,
            &self.names,
            &self.occurrences,
        ))?)
    }

    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>> {
        Ok(plan_revision(
            revision,
            Some(&self.event),
            &self.names,
            &self.occurrences,
            since,
            Direction::Apply,
        )?
        .skipped)
    }
}

impl LockedRecord for LockedEvent {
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
            let occurrences = if self.0.is_some() {
                read_occurrences(id).await?
            } else {
                Vec::new()
            };
            let mut plan = plan_revision(
                revision,
                self.0.as_ref(),
                &names,
                &occurrences,
                since,
                direction,
            )?;
            let park_id = self
                .0
                .as_ref()
                .map(|record| record.park_id)
                .or(plan.park_id);
            if let (Some(park_id), Some(entries)) = (park_id, plan.occurrences.as_ref()) {
                let wanted = entries
                    .iter()
                    .map(|entry| {
                        let members = entry.members.iter().map(|member| MemberRef {
                            kind: member.kind,
                            id: member.id,
                        });
                        members.collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                for (index, members) in wanted.into_iter().enumerate() {
                    let Err(reason) = check_members(park_id, members).await? else {
                        continue;
                    };
                    // A member since removed can't come back: undoing leaves the list, Accepting is refused
                    if direction == Direction::Undo {
                        plan.occurrences = None;
                        plan.skipped.push("occurrences".to_owned());
                        break;
                    }
                    let position = index + 1;
                    laravel::validation::invalid!(revision => format!("Occurrence {position}: {reason}"));
                }
            }
            if plan.name.is_some()
                || plan.season.is_some()
                || plan.names.is_some()
                || plan.occurrences.is_some()
            {
                let name = plan
                    .name
                    .or_else(|| self.0.as_ref().map(|record| record.name.clone()))
                    .ok_or_else(|| laravel::Error::msg("An Event needs a name"))?;
                let season = plan
                    .season
                    .or_else(|| self.0.as_ref().map(|record| record.season))
                    .ok_or_else(|| laravel::Error::msg("An Event needs a Season"))?;
                let park_id = if let Some(current) = &self.0 {
                    current.park_id
                } else {
                    let id = plan
                        .park_id
                        .ok_or_else(|| laravel::Error::msg("An Event needs a Park"))?;
                    check_park_exists(RecordType::Event, id).await?;
                    id
                };
                Event::write_revision(
                    id,
                    self.0,
                    name,
                    park_id,
                    season,
                    plan.names,
                    plan.occurrences,
                )
                .await?;
            }
            Ok(plan.skipped)
        })
    }
}

struct RevisionPlan {
    name: Option<String>,
    park_id: Option<Uuid>,
    season: Option<Season>,
    names: Option<Vec<NameHistoryEntry>>,
    occurrences: Option<Vec<OccurrenceEntry>>,
    skipped: Vec<String>,
}

fn plan_revision(
    revision: &Revision,
    event: Option<&Event>,
    before_names: &[NameHistoryEntry],
    before_occurrences: &[OccurrenceEntry],
    since: &[String],
    direction: Direction,
) -> laravel::Result<RevisionPlan> {
    let changes = EventChanges::decode(revision)?;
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
    let mut name = changes
        .name
        .as_ref()
        .and_then(|change| {
            planned(
                eligible("name"),
                undo,
                change,
                event.map(|record| &record.name),
            )
        })
        .flatten();
    let park_id = planned_ref(
        eligible("park"),
        undo,
        changes.park.as_ref(),
        event.map(|record| &record.park_id),
        |park| park.id,
    )
    .flatten();
    let season = changes
        .season
        .as_ref()
        .and_then(|change| {
            planned(
                eligible("season"),
                undo,
                change,
                event.map(|record| &record.season),
            )
        })
        .flatten();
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
    // One list field: it fits whole or is Superseded. See ADR 0012.
    let occurrences = changes
        .occurrences
        .as_ref()
        .filter(|_| eligible("occurrences"))
        .and_then(|change| {
            if undo {
                change.reverted_from(before_occurrences)
            } else {
                change.applied_to(before_occurrences)
            }
        })
        .filter(|entries| {
            let mut ids = HashSet::new();
            entries.iter().all(|entry| ids.insert(entry.id))
        });
    if (changes.name.is_some() && name.is_none())
        || (changes.name_history.is_some() && names.is_none())
    {
        name = None;
        names = None;
    }
    let skipped = [
        ("name", changes.name.is_some(), name.is_some()),
        ("park", changes.park.is_some(), park_id.is_some()),
        ("season", changes.season.is_some(), season.is_some()),
        (
            "name_history",
            changes.name_history.is_some(),
            names.is_some(),
        ),
        (
            "occurrences",
            changes.occurrences.is_some(),
            occurrences.is_some(),
        ),
    ]
    .into_iter()
    .filter(|(field, changed, applied)| *changed && !applied && !was_skipped(field))
    .map(|(field, _, _)| field.to_owned())
    .collect();
    Ok(RevisionPlan {
        name,
        park_id,
        season,
        names,
        occurrences,
        skipped,
    })
}
