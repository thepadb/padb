//! Hotel and history models. See ADR 0024.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::http::resources::hotel::HotelResource;

use super::revision::{
    CurrentRecord, Direction, FieldChange, HistoryChange, LockedRecord, NameHistoryChange,
    NameHistoryEntry, RecordQuery, RecordType, Revision, RevisionDescription, RevisionRecord,
    RevisionState,
};
use super::{DatePrecision, ParkStatus, PartialDate, Resort, StatusHistoryEntry, User};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct HotelChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resort_id: Option<FieldChange<Uuid>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_history: Option<NameHistoryChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_history: Option<HistoryChange<StatusHistoryEntry>>,
}

impl HotelChanges {
    const SCHEMA_VERSION: i32 = 1;

    fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.resort_id.is_none()
            && self.name_history.is_none()
            && self.status_history.is_none()
    }

    fn decode(schema_version: i32, changes: &Map<String, Value>) -> laravel::Result<Self> {
        if schema_version != Self::SCHEMA_VERSION {
            return Err(laravel::abort_with(
                409,
                format!(
                    "Unsupported Hotel Revision schema version {}",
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
pub struct Hotel {
    pub id: Uuid,
    pub name: String,
    pub resort_id: Uuid,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct HotelStatusHistory {
    pub id: i64,
    pub hotel_id: Uuid,
    pub position: i32,
    pub status: ParkStatus,
    pub began_date: Option<Date>,
    pub began_precision: Option<DatePrecision>,
}

#[model]
pub struct HotelNameHistory {
    pub id: i64,
    pub hotel_id: Uuid,
    pub position: i32,
    pub name: String,
    pub first_used_date: Option<Date>,
    pub first_used_precision: Option<DatePrecision>,
}

impl From<HotelNameHistory> for NameHistoryEntry {
    fn from(entry: HotelNameHistory) -> Self {
        Self {
            name: entry.name,
            first_used: PartialDate::read_stored(entry.first_used_date, entry.first_used_precision),
        }
    }
}

impl From<HotelStatusHistory> for StatusHistoryEntry {
    fn from(entry: HotelStatusHistory) -> Self {
        Self {
            status: entry.status,
            began: PartialDate::read_stored(entry.began_date, entry.began_precision),
        }
    }
}

#[derive(Default)]
pub(crate) struct HotelDetails {
    pub names: Vec<NameHistoryEntry>,
    pub statuses: Vec<StatusHistoryEntry>,
}

impl HotelDetails {
    pub async fn load(ids: Vec<Uuid>) -> laravel::Result<HashMap<Uuid, Self>> {
        let mut details: HashMap<Uuid, Self> = HashMap::new();
        if ids.is_empty() {
            return Ok(details);
        }
        for entry in HotelNameHistory::query()
            .filter(HotelNameHistory::hotel_id.is_in(ids.clone()))
            .order_by(HotelNameHistory::position)
            .get()
            .await?
        {
            details
                .entry(entry.hotel_id)
                .or_default()
                .names
                .push(entry.into());
        }
        for entry in HotelStatusHistory::query()
            .filter(HotelStatusHistory::hotel_id.is_in(ids))
            .order_by(HotelStatusHistory::position)
            .get()
            .await?
        {
            details
                .entry(entry.hotel_id)
                .or_default()
                .statuses
                .push(entry.into());
        }
        Ok(details)
    }
}
#[derive(Default)]
pub(crate) struct HotelFields {
    pub names: Option<Vec<NameHistoryEntry>>,
    pub statuses: Option<Vec<StatusHistoryEntry>>,
}

#[derive(Debug)]
pub(crate) enum InvalidHotelSave {
    EmptyNameHistory,
    BlankName(usize),
}

impl std::fmt::Display for InvalidHotelSave {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyNameHistory => {
                f.write_str("A Hotel needs at least one name, the last being its current name")
            }
            Self::BlankName(index) => write!(f, "name_history[{index}].name must not be blank"),
        }
    }
}

pub(crate) enum HotelTarget {
    New { resort_id: Uuid },
    Existing { id: Uuid, version: i64 },
}

pub(crate) enum HotelSave {
    Create {
        name: String,
    },
    Rename {
        name: String,
        first_used: Option<crate::models::PartialDate>,
    },
    CorrectName {
        name: String,
        first_used: Option<crate::models::PartialDate>,
    },
    ChangeStatus {
        entry: StatusHistoryEntry,
        replace: bool,
    },
    Fields(HotelFields),
}

pub(crate) enum HotelSaveResult {
    Saved(Hotel),
    Pending,
    NotFound,
    Stale,
    Unchanged,
    NotOnboarded,
    UnsupportedEdit,
    Banned,
    TermsOutdated,
    Invalid(InvalidHotelSave),
}

impl Hotel {
    // See ADR 0012, ADR 0018 and ADR 0024.
    pub(crate) async fn save_revision(
        target: HotelTarget,
        contributor_id: i64,
        edit: HotelSave,
    ) -> laravel::Result<HotelSaveResult> {
        db::transaction(async move |_| {
            let author = User::query()
                .filter(User::id.eq(contributor_id))
                .filter(User::email.is_not_null() & User::terms_accepted_at.is_not_null())
                .shared_lock()
                .first()
                .await?;
            let Some(author) = author else {
                return Ok(HotelSaveResult::NotOnboarded);
            };
            if !author.has_completed_onboarding() {
                return Ok(HotelSaveResult::NotOnboarded);
            }
            // See ADR 0013.
            if author.banned_at.is_some() {
                return Ok(HotelSaveResult::Banned);
            }
            if author.needs_terms() {
                return Ok(HotelSaveResult::TermsOutdated);
            }

            let pending = author.review_passed_at.is_none();
            let (hotel, resort_id) = match target {
                HotelTarget::Existing { id, version } => {
                    let Some(hotel) = Hotel::query()
                        .filter(Hotel::id.eq(id))
                        .lock_for_update()
                        .first()
                        .await?
                    else {
                        return Ok(HotelSaveResult::NotFound);
                    };
                    if hotel.version != version {
                        return Ok(HotelSaveResult::Stale);
                    }
                    let resort_id = hotel.resort_id;
                    (Some(hotel), resort_id)
                }
                HotelTarget::New { resort_id } => {
                    if !lock_resort(resort_id).await? {
                        return Ok(HotelSaveResult::NotFound);
                    }
                    (None, resort_id)
                }
            };
            let id = hotel
                .as_ref()
                .map_or_else(laravel::str::uuid7, |hotel| hotel.id);
            let before_names = if hotel.is_some() {
                read_names(id).await?
            } else {
                Vec::new()
            };
            let before_statuses = if hotel.is_some()
                && (matches!(&edit, HotelSave::ChangeStatus { .. })
                    || matches!(&edit, HotelSave::Fields(fields) if fields.statuses.is_some()))
            {
                read_statuses(id).await?
            } else {
                Vec::new()
            };
            let HotelFields { names, statuses } = match (hotel.is_some(), edit) {
                (false, HotelSave::Create { name }) => HotelFields {
                    names: Some(vec![NameHistoryEntry {
                        name,
                        first_used: None,
                    }]),
                    ..HotelFields::default()
                },
                (_, HotelSave::Fields(fields)) => fields,
                (true, HotelSave::Rename { name, first_used }) => {
                    let mut names = before_names.clone();
                    names.push(NameHistoryEntry { name, first_used });
                    HotelFields {
                        names: Some(names),
                        ..HotelFields::default()
                    }
                }
                (true, HotelSave::CorrectName { name, first_used }) => {
                    let mut names = before_names.clone();
                    let Some(last) = names.last_mut() else {
                        return Ok(HotelSaveResult::Invalid(InvalidHotelSave::EmptyNameHistory));
                    };
                    *last = NameHistoryEntry { name, first_used };
                    HotelFields {
                        names: Some(names),
                        ..HotelFields::default()
                    }
                }
                (true, HotelSave::ChangeStatus { entry, replace }) => {
                    let mut statuses = before_statuses.clone();
                    if replace {
                        statuses.pop();
                    }
                    statuses.push(entry);
                    HotelFields {
                        statuses: Some(statuses),
                        ..HotelFields::default()
                    }
                }
                _ => return Ok(HotelSaveResult::UnsupportedEdit),
            };
            let name = if let Some(names) = &names {
                let Some(last) = names.last() else {
                    return Ok(HotelSaveResult::Invalid(InvalidHotelSave::EmptyNameHistory));
                };
                if let Some(index) = names.iter().position(|entry| entry.name.trim().is_empty()) {
                    return Ok(HotelSaveResult::Invalid(InvalidHotelSave::BlankName(index)));
                }
                last.name.clone()
            } else if let Some(hotel) = &hotel {
                hotel.name.clone()
            } else {
                return Ok(HotelSaveResult::Invalid(InvalidHotelSave::EmptyNameHistory));
            };
            let changes = HotelChanges {
                name: FieldChange::between(hotel.as_ref().map(|hotel| &hotel.name), &name),
                resort_id: FieldChange::between(
                    hotel.as_ref().map(|hotel| &hotel.resort_id),
                    &resort_id,
                ),
                name_history: names
                    .as_ref()
                    .and_then(|names| HistoryChange::between(&before_names, names)),
                status_history: statuses
                    .as_ref()
                    .and_then(|statuses| HistoryChange::between(&before_statuses, statuses)),
            };
            if changes.is_empty() {
                return Ok(HotelSaveResult::Unchanged);
            }
            let names = names.filter(|_| changes.name_history.is_some());
            let statuses = statuses.filter(|_| changes.status_history.is_some());
            // See ADR 0012.
            let Value::Object(changes) = serde_json::to_value(changes)? else {
                unreachable!("Hotel Changes serialize as an object");
            };
            create!(Revision {
                record_type: RecordType::Hotel,
                record_id: id,
                contributor_id,
                changes: Json(changes),
                schema_version: HotelChanges::SCHEMA_VERSION,
                accepted_at: (!pending).then(laravel::now),
            })
            .await?;
            if pending {
                return Ok(HotelSaveResult::Pending);
            }

            let hotel = Self::write_revision(id, hotel, name, resort_id, names, statuses).await?;
            Ok(HotelSaveResult::Saved(hotel))
        })
        .await
    }

    async fn write_revision(
        id: Uuid,
        hotel: Option<Hotel>,
        name: String,
        resort_id: Uuid,
        names: Option<Vec<NameHistoryEntry>>,
        statuses: Option<Vec<StatusHistoryEntry>>,
    ) -> laravel::Result<Hotel> {
        let hotel = if let Some(mut hotel) = hotel {
            let version = hotel.version + 1;
            update!(hotel { name, version }).await?;
            hotel
        } else {
            create!(Hotel {
                id,
                name,
                resort_id
            })
            .await?
        };
        if let Some(names) = names {
            HotelNameHistory::query()
                .filter(HotelNameHistory::hotel_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in names.into_iter().enumerate() {
                let (first_used_date, first_used_precision) =
                    entry.first_used.map(PartialDate::to_stored).unzip();
                create!(HotelNameHistory {
                    hotel_id: id,
                    position: position as i32,
                    name: entry.name,
                    first_used_date,
                    first_used_precision,
                })
                .await?;
            }
        }
        if let Some(statuses) = statuses {
            HotelStatusHistory::query()
                .filter(HotelStatusHistory::hotel_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in statuses.into_iter().enumerate() {
                let (began_date, began_precision) = entry.began.map(PartialDate::to_stored).unzip();
                create!(HotelStatusHistory {
                    hotel_id: id,
                    position: position as i32,
                    status: entry.status,
                    began_date,
                    began_precision,
                })
                .await?;
            }
        }
        RecordType::Hotel.record_change(id).await?;
        Ok(hotel)
    }
}

async fn lock_resort(id: Uuid) -> laravel::Result<bool> {
    Ok(Resort::query()
        .filter(Resort::id.eq(id))
        .shared_lock()
        .first()
        .await?
        .is_some())
}

async fn read_names(id: Uuid) -> laravel::Result<Vec<NameHistoryEntry>> {
    Ok(HotelNameHistory::query()
        .filter(HotelNameHistory::hotel_id.eq(id))
        .order_by(HotelNameHistory::position)
        .get()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

async fn read_statuses(id: Uuid) -> laravel::Result<Vec<StatusHistoryEntry>> {
    Ok(HotelStatusHistory::query()
        .filter(HotelStatusHistory::hotel_id.eq(id))
        .order_by(HotelStatusHistory::position)
        .get()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

pub(super) struct HotelRevisionRecord;

struct LockedHotel(Option<Hotel>);

struct CurrentHotel {
    hotel: Hotel,
    details: HotelDetails,
}

// See ADR 0012.
impl RevisionRecord for HotelRevisionRecord {
    fn label(&self) -> &'static str {
        "Hotel"
    }

    fn key(&self) -> &'static str {
        "hotel"
    }

    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription> {
        let changes = HotelChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(RevisionDescription {
            creation: changes.is_creation(),
            changes: serde_json::to_value(&changes)?,
            proposed_name: changes.name.and_then(|name| name.to),
        })
    }

    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>> {
        Box::pin(async move {
            let hotel = Hotel::query()
                .filter(Hotel::id.eq(id))
                .lock_for_update()
                .first()
                .await?;
            Ok(Box::new(LockedHotel(hotel)) as Box<dyn LockedRecord>)
        })
    }

    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()> {
        Box::pin(async move {
            super::placed::Owner {
                kind: super::placed::OwnerKind::Hotel,
                id,
            }
            .check_remove()
            .await?;
            Hotel::query().filter(Hotel::id.eq(id)).delete().await?;
            Ok(())
        })
    }

    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>> {
        Box::pin(async move {
            Ok(Hotel::query()
                .find_many(ids)
                .await?
                .into_iter()
                .map(|hotel| (hotel.id, hotel.name))
                .collect())
        })
    }

    fn current(
        &self,
        ids: HashSet<Uuid>,
    ) -> RecordQuery<'_, HashMap<Uuid, Box<dyn CurrentRecord>>> {
        Box::pin(async move {
            let hotels = Hotel::query().find_many(ids).await?;
            let mut details =
                HotelDetails::load(hotels.iter().map(|hotel| hotel.id).collect()).await?;
            Ok(hotels
                .into_iter()
                .map(|hotel| {
                    let id = hotel.id;
                    let details = details.remove(&id).unwrap_or_default();
                    (
                        id,
                        Box::new(CurrentHotel { hotel, details }) as Box<dyn CurrentRecord>,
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
        let changes = HotelChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(preview_skipped(
            revision,
            &changes,
            None,
            &HotelDetails::default(),
            since,
        ))
    }
}

impl CurrentRecord for CurrentHotel {
    fn name(&self) -> &str {
        &self.hotel.name
    }

    fn resource(&self) -> laravel::Result<Value> {
        Ok(serde_json::to_value(HotelResource::from_hotel(
            &self.hotel,
            &self.details,
        ))?)
    }

    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>> {
        let changes = HotelChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(preview_skipped(
            revision,
            &changes,
            Some(&self.hotel),
            &self.details,
            since,
        ))
    }
}

impl LockedRecord for LockedHotel {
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
            let changes = HotelChanges::decode(revision.schema_version, &revision.changes.0)?;
            apply_revision(revision, &changes, self.0, since, direction).await
        })
    }
}

fn preview_skipped(
    revision: &Revision,
    changes: &HotelChanges,
    hotel: Option<&Hotel>,
    details: &HotelDetails,
    since: &[String],
) -> Vec<String> {
    let direction = if revision.state == RevisionState::Accepted {
        Direction::Undo
    } else {
        Direction::Apply
    };
    plan_revision(revision, changes, hotel, details, since, direction).skipped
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
    names: Option<Vec<NameHistoryEntry>>,
    statuses: Option<Vec<StatusHistoryEntry>>,
    skipped: Vec<String>,
}

async fn apply_revision(
    revision: &Revision,
    changes: &HotelChanges,
    hotel: Option<Hotel>,
    since: &[String],
    direction: Direction,
) -> laravel::Result<Vec<String>> {
    let id = revision.record_id;
    let mut details = HotelDetails::default();
    if changes.name_history.is_some() {
        details.names = read_names(id).await?;
    }
    if changes.status_history.is_some() {
        details.statuses = read_statuses(id).await?;
    }
    let RevisionPlan {
        name,
        names,
        statuses,
        skipped,
    } = plan_revision(
        revision,
        changes,
        hotel.as_ref(),
        &details,
        since,
        direction,
    );
    if name.is_some() || names.is_some() || statuses.is_some() {
        let name = name
            .or_else(|| hotel.as_ref().map(|hotel| hotel.name.clone()))
            .ok_or_else(|| laravel::Error::msg("A Hotel needs a name"))?;
        let resort_id = match &hotel {
            Some(hotel) => hotel.resort_id,
            None => {
                let resort_id = changes
                    .resort_id
                    .as_ref()
                    .and_then(|change| change.to)
                    .ok_or_else(|| laravel::Error::msg("A Hotel needs a Resort"))?;
                if !lock_resort(resort_id).await? {
                    laravel::validation::invalid!(revision => "The Resort was removed.");
                }
                resort_id
            }
        };
        Hotel::write_revision(id, hotel, name, resort_id, names, statuses).await?;
    }
    Ok(skipped)
}

// See ADR 0012 and ADR 0018.
fn plan_revision(
    revision: &Revision,
    changes: &HotelChanges,
    hotel: Option<&Hotel>,
    details: &HotelDetails,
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
        .and_then(|change| field_value(change, hotel.map(|hotel| &hotel.name), undo));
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
    if (changes.name.is_some() && name.is_none())
        || (changes.name_history.is_some() && names.is_none())
    {
        name = None;
        names = None;
    }
    let skipped = [
        ("name", changes.name.is_some(), name.is_some()),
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
        names,
        statuses,
        skipped,
    }
}
