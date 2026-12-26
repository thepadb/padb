//! District and history models. See ADR 0024.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::http::resources::district::DistrictResource;

use super::revision::{
    CurrentRecord, Direction, FieldChange, HistoryChange, LockedRecord, NameHistoryChange,
    NameHistoryEntry, RecordQuery, RecordType, Revision, RevisionDescription, RevisionRecord,
    RevisionState,
};
use super::{DatePrecision, ParkStatus, PartialDate, Resort, StatusHistoryEntry, User};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct DistrictChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resort_id: Option<FieldChange<Uuid>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_history: Option<NameHistoryChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_history: Option<HistoryChange<StatusHistoryEntry>>,
}

impl DistrictChanges {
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
                    "Unsupported District Revision schema version {}",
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
pub struct District {
    pub id: Uuid,
    pub name: String,
    pub resort_id: Uuid,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct DistrictStatusHistory {
    pub id: i64,
    pub district_id: Uuid,
    pub position: i32,
    pub status: ParkStatus,
    pub began_date: Option<Date>,
    pub began_precision: Option<DatePrecision>,
}

#[model]
pub struct DistrictNameHistory {
    pub id: i64,
    pub district_id: Uuid,
    pub position: i32,
    pub name: String,
    pub first_used_date: Option<Date>,
    pub first_used_precision: Option<DatePrecision>,
}

impl From<DistrictNameHistory> for NameHistoryEntry {
    fn from(entry: DistrictNameHistory) -> Self {
        Self {
            name: entry.name,
            first_used: PartialDate::read_stored(entry.first_used_date, entry.first_used_precision),
        }
    }
}

impl From<DistrictStatusHistory> for StatusHistoryEntry {
    fn from(entry: DistrictStatusHistory) -> Self {
        Self {
            status: entry.status,
            began: PartialDate::read_stored(entry.began_date, entry.began_precision),
        }
    }
}

#[derive(Default)]
pub(crate) struct DistrictDetails {
    pub names: Vec<NameHistoryEntry>,
    pub statuses: Vec<StatusHistoryEntry>,
}

impl DistrictDetails {
    pub async fn load(ids: Vec<Uuid>) -> laravel::Result<HashMap<Uuid, Self>> {
        let mut details: HashMap<Uuid, Self> = HashMap::new();
        if ids.is_empty() {
            return Ok(details);
        }
        for entry in DistrictNameHistory::query()
            .filter(DistrictNameHistory::district_id.is_in(ids.clone()))
            .order_by(DistrictNameHistory::position)
            .get()
            .await?
        {
            details
                .entry(entry.district_id)
                .or_default()
                .names
                .push(entry.into());
        }
        for entry in DistrictStatusHistory::query()
            .filter(DistrictStatusHistory::district_id.is_in(ids))
            .order_by(DistrictStatusHistory::position)
            .get()
            .await?
        {
            details
                .entry(entry.district_id)
                .or_default()
                .statuses
                .push(entry.into());
        }
        Ok(details)
    }
}
#[derive(Default)]
pub(crate) struct DistrictFields {
    pub names: Option<Vec<NameHistoryEntry>>,
    pub statuses: Option<Vec<StatusHistoryEntry>>,
}

#[derive(Debug)]
pub(crate) enum InvalidDistrictSave {
    EmptyNameHistory,
    BlankName(usize),
}

impl std::fmt::Display for InvalidDistrictSave {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyNameHistory => {
                f.write_str("A District needs at least one name, the last being its current name")
            }
            Self::BlankName(index) => write!(f, "name_history[{index}].name must not be blank"),
        }
    }
}

pub(crate) enum DistrictTarget {
    New { resort_id: Uuid },
    Existing { id: Uuid, version: i64 },
}

pub(crate) enum DistrictSave {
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
    Fields(DistrictFields),
}

pub(crate) enum DistrictSaveResult {
    Saved(District),
    Pending,
    NotFound,
    Stale,
    Unchanged,
    NotOnboarded,
    UnsupportedEdit,
    Banned,
    TermsOutdated,
    Invalid(InvalidDistrictSave),
}

impl District {
    // See ADR 0012, ADR 0018 and ADR 0024.
    pub(crate) async fn save_revision(
        target: DistrictTarget,
        contributor_id: i64,
        edit: DistrictSave,
    ) -> laravel::Result<DistrictSaveResult> {
        db::transaction(async move |_| {
            let author = User::query()
                .filter(User::id.eq(contributor_id))
                .filter(User::email.is_not_null() & User::terms_accepted_at.is_not_null())
                .shared_lock()
                .first()
                .await?;
            let Some(author) = author else {
                return Ok(DistrictSaveResult::NotOnboarded);
            };
            if !author.has_completed_onboarding() {
                return Ok(DistrictSaveResult::NotOnboarded);
            }
            // See ADR 0013.
            if author.banned_at.is_some() {
                return Ok(DistrictSaveResult::Banned);
            }
            if author.needs_terms() {
                return Ok(DistrictSaveResult::TermsOutdated);
            }

            let pending = author.review_passed_at.is_none();
            let (district, resort_id) = match target {
                DistrictTarget::Existing { id, version } => {
                    let Some(district) = District::query()
                        .filter(District::id.eq(id))
                        .lock_for_update()
                        .first()
                        .await?
                    else {
                        return Ok(DistrictSaveResult::NotFound);
                    };
                    if district.version != version {
                        return Ok(DistrictSaveResult::Stale);
                    }
                    let resort_id = district.resort_id;
                    (Some(district), resort_id)
                }
                DistrictTarget::New { resort_id } => {
                    if !lock_resort(resort_id).await? {
                        return Ok(DistrictSaveResult::NotFound);
                    }
                    (None, resort_id)
                }
            };
            let id = district
                .as_ref()
                .map_or_else(laravel::str::uuid7, |district| district.id);
            let before_names = if district.is_some() {
                read_names(id).await?
            } else {
                Vec::new()
            };
            let before_statuses = if district.is_some()
                && (matches!(&edit, DistrictSave::ChangeStatus { .. })
                    || matches!(&edit, DistrictSave::Fields(fields) if fields.statuses.is_some()))
            {
                read_statuses(id).await?
            } else {
                Vec::new()
            };
            let DistrictFields { names, statuses } = match (district.is_some(), edit) {
                (false, DistrictSave::Create { name }) => DistrictFields {
                    names: Some(vec![NameHistoryEntry {
                        name,
                        first_used: None,
                    }]),
                    ..DistrictFields::default()
                },
                (_, DistrictSave::Fields(fields)) => fields,
                (true, DistrictSave::Rename { name, first_used }) => {
                    let mut names = before_names.clone();
                    names.push(NameHistoryEntry { name, first_used });
                    DistrictFields {
                        names: Some(names),
                        ..DistrictFields::default()
                    }
                }
                (true, DistrictSave::CorrectName { name, first_used }) => {
                    let mut names = before_names.clone();
                    let Some(last) = names.last_mut() else {
                        return Ok(DistrictSaveResult::Invalid(
                            InvalidDistrictSave::EmptyNameHistory,
                        ));
                    };
                    *last = NameHistoryEntry { name, first_used };
                    DistrictFields {
                        names: Some(names),
                        ..DistrictFields::default()
                    }
                }
                (true, DistrictSave::ChangeStatus { entry, replace }) => {
                    let mut statuses = before_statuses.clone();
                    if replace {
                        statuses.pop();
                    }
                    statuses.push(entry);
                    DistrictFields {
                        statuses: Some(statuses),
                        ..DistrictFields::default()
                    }
                }
                _ => return Ok(DistrictSaveResult::UnsupportedEdit),
            };
            let name = if let Some(names) = &names {
                let Some(last) = names.last() else {
                    return Ok(DistrictSaveResult::Invalid(
                        InvalidDistrictSave::EmptyNameHistory,
                    ));
                };
                if let Some(index) = names.iter().position(|entry| entry.name.trim().is_empty()) {
                    return Ok(DistrictSaveResult::Invalid(InvalidDistrictSave::BlankName(
                        index,
                    )));
                }
                last.name.clone()
            } else if let Some(district) = &district {
                district.name.clone()
            } else {
                return Ok(DistrictSaveResult::Invalid(
                    InvalidDistrictSave::EmptyNameHistory,
                ));
            };
            let changes = DistrictChanges {
                name: FieldChange::between(district.as_ref().map(|district| &district.name), &name),
                resort_id: FieldChange::between(
                    district.as_ref().map(|district| &district.resort_id),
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
                return Ok(DistrictSaveResult::Unchanged);
            }
            let names = names.filter(|_| changes.name_history.is_some());
            let statuses = statuses.filter(|_| changes.status_history.is_some());
            // See ADR 0012.
            let Value::Object(changes) = serde_json::to_value(changes)? else {
                unreachable!("District Changes serialize as an object");
            };
            create!(Revision {
                record_type: RecordType::District,
                record_id: id,
                contributor_id,
                changes: Json(changes),
                schema_version: DistrictChanges::SCHEMA_VERSION,
                accepted_at: (!pending).then(laravel::now),
            })
            .await?;
            if pending {
                return Ok(DistrictSaveResult::Pending);
            }

            let district =
                Self::write_revision(id, district, name, resort_id, names, statuses).await?;
            Ok(DistrictSaveResult::Saved(district))
        })
        .await
    }

    async fn write_revision(
        id: Uuid,
        district: Option<District>,
        name: String,
        resort_id: Uuid,
        names: Option<Vec<NameHistoryEntry>>,
        statuses: Option<Vec<StatusHistoryEntry>>,
    ) -> laravel::Result<District> {
        let district = if let Some(mut district) = district {
            let version = district.version + 1;
            update!(district { name, version }).await?;
            district
        } else {
            create!(District {
                id,
                name,
                resort_id
            })
            .await?
        };
        if let Some(names) = names {
            DistrictNameHistory::query()
                .filter(DistrictNameHistory::district_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in names.into_iter().enumerate() {
                let (first_used_date, first_used_precision) =
                    entry.first_used.map(PartialDate::to_stored).unzip();
                create!(DistrictNameHistory {
                    district_id: id,
                    position: position as i32,
                    name: entry.name,
                    first_used_date,
                    first_used_precision,
                })
                .await?;
            }
        }
        if let Some(statuses) = statuses {
            DistrictStatusHistory::query()
                .filter(DistrictStatusHistory::district_id.eq(id))
                .delete()
                .await?;
            for (position, entry) in statuses.into_iter().enumerate() {
                let (began_date, began_precision) = entry.began.map(PartialDate::to_stored).unzip();
                create!(DistrictStatusHistory {
                    district_id: id,
                    position: position as i32,
                    status: entry.status,
                    began_date,
                    began_precision,
                })
                .await?;
            }
        }
        RecordType::District.record_change(id).await?;
        Ok(district)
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
    Ok(DistrictNameHistory::query()
        .filter(DistrictNameHistory::district_id.eq(id))
        .order_by(DistrictNameHistory::position)
        .get()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

async fn read_statuses(id: Uuid) -> laravel::Result<Vec<StatusHistoryEntry>> {
    Ok(DistrictStatusHistory::query()
        .filter(DistrictStatusHistory::district_id.eq(id))
        .order_by(DistrictStatusHistory::position)
        .get()
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

pub(super) struct DistrictRevisionRecord;

struct LockedDistrict(Option<District>);

struct CurrentDistrict {
    district: District,
    details: DistrictDetails,
}

// See ADR 0012.
impl RevisionRecord for DistrictRevisionRecord {
    fn label(&self) -> &'static str {
        "District"
    }

    fn key(&self) -> &'static str {
        "district"
    }

    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription> {
        let changes = DistrictChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(RevisionDescription {
            creation: changes.is_creation(),
            changes: serde_json::to_value(&changes)?,
            proposed_name: changes.name.and_then(|name| name.to),
        })
    }

    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>> {
        Box::pin(async move {
            let district = District::query()
                .filter(District::id.eq(id))
                .lock_for_update()
                .first()
                .await?;
            Ok(Box::new(LockedDistrict(district)) as Box<dyn LockedRecord>)
        })
    }

    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()> {
        Box::pin(async move {
            super::placed::Owner {
                kind: super::placed::OwnerKind::District,
                id,
            }
            .check_remove()
            .await?;
            District::query()
                .filter(District::id.eq(id))
                .delete()
                .await?;
            Ok(())
        })
    }

    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>> {
        Box::pin(async move {
            Ok(District::query()
                .find_many(ids)
                .await?
                .into_iter()
                .map(|district| (district.id, district.name))
                .collect())
        })
    }

    fn current(
        &self,
        ids: HashSet<Uuid>,
    ) -> RecordQuery<'_, HashMap<Uuid, Box<dyn CurrentRecord>>> {
        Box::pin(async move {
            let districts = District::query().find_many(ids).await?;
            let mut details =
                DistrictDetails::load(districts.iter().map(|district| district.id).collect())
                    .await?;
            Ok(districts
                .into_iter()
                .map(|district| {
                    let id = district.id;
                    let details = details.remove(&id).unwrap_or_default();
                    (
                        id,
                        Box::new(CurrentDistrict { district, details }) as Box<dyn CurrentRecord>,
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
        let changes = DistrictChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(preview_skipped(
            revision,
            &changes,
            None,
            &DistrictDetails::default(),
            since,
        ))
    }
}

impl CurrentRecord for CurrentDistrict {
    fn name(&self) -> &str {
        &self.district.name
    }

    fn resource(&self) -> laravel::Result<Value> {
        Ok(serde_json::to_value(DistrictResource::from_district(
            &self.district,
            &self.details,
        ))?)
    }

    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>> {
        let changes = DistrictChanges::decode(revision.schema_version, &revision.changes.0)?;
        Ok(preview_skipped(
            revision,
            &changes,
            Some(&self.district),
            &self.details,
            since,
        ))
    }
}

impl LockedRecord for LockedDistrict {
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
            let changes = DistrictChanges::decode(revision.schema_version, &revision.changes.0)?;
            apply_revision(revision, &changes, self.0, since, direction).await
        })
    }
}

fn preview_skipped(
    revision: &Revision,
    changes: &DistrictChanges,
    district: Option<&District>,
    details: &DistrictDetails,
    since: &[String],
) -> Vec<String> {
    let direction = if revision.state == RevisionState::Accepted {
        Direction::Undo
    } else {
        Direction::Apply
    };
    plan_revision(revision, changes, district, details, since, direction).skipped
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
    changes: &DistrictChanges,
    district: Option<District>,
    since: &[String],
    direction: Direction,
) -> laravel::Result<Vec<String>> {
    let id = revision.record_id;
    let mut details = DistrictDetails::default();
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
        district.as_ref(),
        &details,
        since,
        direction,
    );
    if name.is_some() || names.is_some() || statuses.is_some() {
        let name = name
            .or_else(|| district.as_ref().map(|district| district.name.clone()))
            .ok_or_else(|| laravel::Error::msg("A District needs a name"))?;
        let resort_id = match &district {
            Some(district) => district.resort_id,
            None => {
                let resort_id = changes
                    .resort_id
                    .as_ref()
                    .and_then(|change| change.to)
                    .ok_or_else(|| laravel::Error::msg("A District needs a Resort"))?;
                if !lock_resort(resort_id).await? {
                    laravel::validation::invalid!(revision => "The Resort was removed.");
                }
                resort_id
            }
        };
        District::write_revision(id, district, name, resort_id, names, statuses).await?;
    }
    Ok(skipped)
}

// See ADR 0012 and ADR 0018.
fn plan_revision(
    revision: &Revision,
    changes: &DistrictChanges,
    district: Option<&District>,
    details: &DistrictDetails,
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
        .and_then(|change| field_value(change, district.map(|district| &district.name), undo));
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
