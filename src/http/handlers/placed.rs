//! Forms, choices and refusals for the fields every kind placed at a Park shares. See `models::placed`.

use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::{InvalidInput, Sometimes, invalid};
use serde_json::{Map, Value, json};

use crate::http::resources::AreaResource;
use crate::models::moderation::BANNED;
use crate::models::placed::{Owner, OwnerChange, OwnerKind};
use crate::models::{
    Area, HistoryEdit, NameHistoryEntry, PartialDate, PlacedRefusal, Placement, RecordType,
    SaveResult, StatusHistoryEntry,
};

use super::parks::{park_json, parse_entries, status_entries};
use super::rides::parse_optional_uuid;

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeName {
    name: Option<String>,
    operation: String,
    first_used: Option<String>,
    pub version: String,
}

impl ChangeName {
    pub(super) fn edit(&self, record_type: RecordType) -> laravel::Result<HistoryEdit> {
        let Some(name) = self.name.clone().filter(|name| !name.trim().is_empty()) else {
            return Err(missing_name(record_type));
        };
        let first_used = match self.first_used.as_deref().filter(|value| !value.is_empty()) {
            Some(value) => match PartialDate::parse(value) {
                Some(date) => Some(date),
                None => invalid!(first_used => "Enter a year, a month and year, or a full date."),
            },
            None => None,
        };
        let entry = NameHistoryEntry { name, first_used };
        Ok(match self.operation.as_str() {
            "rename" => HistoryEdit::Rename(entry),
            "correct" => HistoryEdit::CorrectName(entry),
            _ => invalid!(save => "Choose how the name changed."),
        })
    }
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeStatus {
    status: Option<Value>,
    began: Option<Value>,
    operation: String,
    pub version: String,
}

impl ChangeStatus {
    pub(super) fn edit(&self) -> laravel::Result<HistoryEdit> {
        let mut entries = status_entries(json!([{ "status": self.status, "began": self.began }]))?;
        let entry = entries.remove(0);
        Ok(match self.operation.as_str() {
            "add" => HistoryEdit::AddStatus(entry),
            "fix" => HistoryEdit::CorrectStatus(entry),
            _ => invalid!(save => "Choose how the Status changed."),
        })
    }
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeNameHistory {
    name_history: Value,
    pub version: String,
}

impl ChangeNameHistory {
    pub(super) fn edit(&self, request: &Request) -> laravel::Result<HistoryEdit> {
        let value = park_json(request)
            .remove("name_history")
            .unwrap_or_else(|| self.name_history.clone());
        Ok(HistoryEdit::NameHistory(parse_entries(
            value,
            "name_history",
            "name",
        )?))
    }
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeStatusHistory {
    status_history: Value,
    pub version: String,
}

impl ChangeStatusHistory {
    pub(super) fn edit(&self, request: &Request) -> laravel::Result<HistoryEdit> {
        let value = park_json(request)
            .remove("status_history")
            .unwrap_or_else(|| self.status_history.clone());
        Ok(HistoryEdit::StatusHistory(status_entries(value)?))
    }
}

/// The Park and Area a new record is placed at.
pub(super) struct NewPlacement {
    owner: Owner,
    area_id: Option<Uuid>,
}

impl NewPlacement {
    pub fn parse(park: Option<String>, area: Option<String>) -> laravel::Result<Self> {
        let Some(park_id) = parse_optional_uuid(park, "park", "Park")? else {
            invalid!(park => "Choose a Park.");
        };
        let area_id = parse_optional_uuid(area, "area", "Area")?;
        Ok(Self {
            owner: Owner::park(park_id),
            area_id,
        })
    }

    pub fn owned(
        park: Option<String>,
        owner: Option<String>,
        area: Option<String>,
    ) -> laravel::Result<Self> {
        let Some(owner) = owner else {
            return Self::parse(park, area);
        };
        if park.is_some() {
            invalid!(owner => "Choose exactly one owner.");
        }
        Ok(Self {
            owner: parse_owner(&owner)?,
            area_id: parse_optional_uuid(area, "area", "Area")?,
        })
    }

    /// Adds the histories from a creation form, which takes a name or a Name History, and a Status or a Status
    /// History. `raw` is the request's JSON, whose histories win over the form's.
    #[allow(clippy::too_many_arguments)]
    pub fn with_histories(
        self,
        record_type: RecordType,
        raw: &mut Map<String, Value>,
        name: Option<String>,
        name_history: Sometimes<Option<Value>>,
        status: Option<Value>,
        began: Option<Value>,
        status_history: Sometimes<Option<Value>>,
    ) -> laravel::Result<Placement> {
        let sent = |value| match value {
            Sometimes::Missing => None,
            Sometimes::Present(value) => Some(Option::<Value>::unwrap_or_default(value)),
        };
        let name = name.filter(|name| !name.trim().is_empty());
        let history = raw.remove("name_history").or_else(|| sent(name_history));
        let names = match (name, history) {
            (Some(_), Some(_)) => invalid!(name => "Send either a name or a Name History."),
            (Some(name), None) => vec![NameHistoryEntry {
                name,
                first_used: None,
            }],
            (None, Some(history)) => parse_entries(history, "name_history", "name")?,
            (None, None) => return Err(missing_name(record_type)),
        };
        let history = raw
            .remove("status_history")
            .or_else(|| sent(status_history));
        let statuses: Vec<StatusHistoryEntry> = match (status, began, history) {
            (Some(_), _, Some(_)) | (_, Some(_), Some(_)) => {
                invalid!(status => "Send either a Status or a Status History.")
            }
            (None, Some(_), None) => invalid!(status => "Choose a Status before adding a date."),
            (Some(status), began, None) => {
                status_entries(json!([{ "status": status, "began": began }]))?
            }
            (None, None, Some(history)) => status_entries(history)?,
            (None, None, None) => Vec::new(),
        };
        Ok(Placement {
            owner: self.owner,
            area_id: self.area_id,
            names,
            statuses,
        })
    }
}

pub(super) fn parse_owner(value: &str) -> laravel::Result<Owner> {
    let invalid_owner = || InvalidInput::new().with("owner", "Choose a Park, Hotel or District.");
    let (kind, id) = value.split_once(':').ok_or_else(invalid_owner)?;
    let kind = match kind {
        "park" => OwnerKind::Park,
        "hotel" => OwnerKind::Hotel,
        "district" => OwnerKind::District,
        _ => return Err(invalid_owner().into()),
    };
    let id = Uuid::parse_str(id).map_err(|_| invalid_owner())?;
    Ok(Owner { kind, id })
}

pub(super) fn owner_change(
    record_type: RecordType,
    park: Sometimes<Option<String>>,
    owner: Sometimes<Option<String>>,
) -> laravel::Result<Option<OwnerChange>> {
    match (park, owner) {
        (Sometimes::Present(_), Sometimes::Present(_)) => {
            invalid!(owner => "Choose exactly one owner.")
        }
        (_, Sometimes::Present(owner)) => parse_owner(owner.as_deref().unwrap_or_default())
            .map(|owner| Some(OwnerChange::Set(owner))),
        (park, _) => Ok(park_change(record_type, park)?.map(OwnerChange::KeepPark)),
    }
}

/// The Park sent with an edit. It can't be cleared, and the save refuses any other than the record's own.
pub(super) fn park_change(
    record_type: RecordType,
    park: Sometimes<Option<String>>,
) -> laravel::Result<Option<Uuid>> {
    let Sometimes::Present(value) = park else {
        return Ok(None);
    };
    match parse_optional_uuid(value, "park", "Park")? {
        Some(id) => Ok(Some(id)),
        None => {
            let kind = record_type.label();
            invalid!(park => format!("A {kind}’s Park cannot be changed."))
        }
    }
}

/// The Area sent with an edit: left alone, cleared or set.
pub(super) fn area_change(
    area: Sometimes<Option<String>>,
) -> laravel::Result<Option<Option<Uuid>>> {
    match area {
        Sometimes::Missing => Ok(None),
        Sometimes::Present(value) => Ok(Some(parse_optional_uuid(value, "area", "Area")?)),
    }
}

pub(super) async fn load_park_areas(park_id: Uuid) -> laravel::Result<Vec<AreaResource>> {
    Ok(Area::query()
        .filter(Area::park_id.eq(park_id))
        .order_by(Area::name)
        .order_by(Area::id)
        .get()
        .await?
        .into_iter()
        .map(|area| AreaResource {
            id: area.id.to_string(),
            name: area.name,
        })
        .collect())
}

fn missing_name(record_type: RecordType) -> laravel::Error {
    let kind = record_type.label();
    InvalidInput::new()
        .with("name", format!("Enter the {kind}’s name."))
        .into()
}

/// The saved record, or none when the save is Pending. `refused` words the kind's own refusals.
pub(super) fn saved<K, R>(
    record_type: RecordType,
    result: SaveResult<K, R>,
    refused: impl FnOnce(R) -> laravel::Result<Option<K>>,
) -> laravel::Result<Option<K>> {
    use SaveResult::*;
    let kind = record_type.label();
    match result {
        Saved(record) => Ok(Some(record)),
        Pending => Ok(None),
        NotFound => Err(laravel::abort(404)),
        Stale => {
            invalid!(save => format!("This {kind} changed while you were editing. Reload the page and try again."))
        }
        Unchanged => invalid!(save => "This save changes nothing."),
        TermsOutdated => {
            invalid!(terms_outdated => "Accept the current contributor terms before saving.", save => "Accept the current contributor terms before saving.")
        }
        Banned => invalid!(save => BANNED),
        NotOnboarded => invalid!(save => "Finish setting up your account before saving."),
        UnsupportedEdit => invalid!(save => format!("This edit cannot be applied to the {kind}.")),
        Refused(refusal) => refuse(record_type, refusal),
        KindRefused(refusal) => refused(refusal),
    }
}

/// The validation error for a refused save of the shared fields.
fn refuse<T>(record_type: RecordType, refusal: PlacedRefusal) -> laravel::Result<T> {
    let kind = record_type.label();
    match refusal {
        PlacedRefusal::UnknownPark => invalid!(park => "Choose an existing Park."),
        PlacedRefusal::UnknownOwner => {
            invalid!(owner => "Choose an existing Park, Hotel or District.")
        }
        PlacedRefusal::InvalidArea => invalid!(area => "Choose one of this Park’s Areas."),
        PlacedRefusal::ParkImmutable => {
            // See ADR 0004: only Rides relocate
            let relocation = if record_type == RecordType::Ride {
                " Record a Relocation as a new Ride."
            } else {
                ""
            };
            invalid!(park => format!("A {kind}’s Park cannot be changed.{relocation}"))
        }
        PlacedRefusal::EmptyNameHistory => {
            invalid!(name => format!("A {kind} needs at least one Name History entry."))
        }
        PlacedRefusal::BlankName(index) => {
            let message = format!("Enter the {kind}’s name.");
            invalid!(name => message.clone(), format!("name_history[{index}].name") => message)
        }
        PlacedRefusal::EmptyStatusHistory => {
            invalid!(status => format!("This {kind} has no Status yet."))
        }
    }
}
