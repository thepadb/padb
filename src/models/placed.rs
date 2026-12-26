//! What every kind of record placed at a Park shares: Name History, Status History, Park and Area. A kind has its
//! own tables ([`placed_record!`]), a [`RecordType`] and a changes struct flattening [`PlacedChanges`], and
//! implements [`Kind`].

mod engine;
mod owner;

pub(crate) use engine::*;
use owner::NamedOwner;
pub(crate) use owner::{Owner, OwnerKind};

use std::collections::{HashMap, HashSet};
use std::future::Future;

use laravel::str::Uuid;
use serde::{Deserialize, Serialize};

use crate::models::{
    Area, District, Event, Hotel, MemberKind, NameHistoryEntry, Occurrence, Park, ParkStatus,
    StatusHistoryEntry,
};

use super::occurrence_member::memberships;
use super::revision::{
    Direction, FieldChange, HistoryChange, NameHistoryChange, RecordType, planned, planned_ref,
};

/// A kind's current record and history tables, implemented by [`placed_record!`].
pub(crate) trait Placed: Sync {
    const MEMBER: MemberKind;

    fn id(&self) -> Uuid;
    fn name(&self) -> &str;
    const MULTI_OWNER: bool;

    fn owner(&self) -> Owner;
    fn area_id(&self) -> Option<Uuid>;
    fn version(&self) -> i64;

    fn area_tags(ids: &[Uuid])
    -> impl Future<Output = laravel::Result<Vec<(Uuid, String)>>> + Send;

    fn names_at_park(id: Uuid) -> impl Future<Output = laravel::Result<Vec<String>>> + Send;

    fn lock_row(id: Uuid) -> impl Future<Output = laravel::Result<Option<Self>>> + Send
    where
        Self: Sized;

    fn find_many(ids: HashSet<Uuid>) -> impl Future<Output = laravel::Result<Vec<Self>>> + Send
    where
        Self: Sized;

    fn delete(id: Uuid) -> impl Future<Output = laravel::Result<()>> + Send;

    fn load_histories(
        ids: Vec<Uuid>,
    ) -> impl Future<Output = laravel::Result<HashMap<Uuid, Histories>>> + Send;

    /// Replaces each history given, whole. See ADR 0012.
    fn write_histories(
        id: Uuid,
        names: Option<Vec<NameHistoryEntry>>,
        statuses: Option<Vec<StatusHistoryEntry>>,
    ) -> impl Future<Output = laravel::Result<()>> + Send;
}

/// Declares a kind's history models, and implements [`Placed`] for its model, which has `id`, `name`, `park_id`,
/// `area_id` and `version`.
macro_rules! placed_record {
    ($record:ident, $owner:ident, $names:ident, $statuses:ident $(, $multi:ident)?) => {
        #[laravel::model::model]
        pub struct $names {
            pub id: i64,
            pub $owner: laravel::str::Uuid,
            pub position: i32,
            pub name: String,
            pub first_used_date: Option<laravel::time::civil::Date>,
            pub first_used_precision: Option<$crate::models::DatePrecision>,
        }

        #[laravel::model::model]
        pub struct $statuses {
            pub id: i64,
            pub $owner: laravel::str::Uuid,
            pub position: i32,
            pub status: $crate::models::ParkStatus,
            pub began_date: Option<laravel::time::civil::Date>,
            pub began_precision: Option<$crate::models::DatePrecision>,
        }

        impl $crate::models::placed::Placed for $record {
            const MEMBER: $crate::models::MemberKind = $crate::models::MemberKind::$record;

            fn id(&self) -> laravel::str::Uuid {
                self.id
            }

            fn name(&self) -> &str {
                &self.name
            }

            $crate::models::placed::placed_owner!($($multi)?);

            fn area_id(&self) -> Option<laravel::str::Uuid> {
                self.area_id
            }

            fn version(&self) -> i64 {
                self.version
            }

            async fn area_tags(
                ids: &[laravel::str::Uuid],
            ) -> laravel::Result<Vec<(laravel::str::Uuid, String)>> {
                Ok($record::query()
                    .filter($record::area_id.is_in(ids.to_vec()))
                    .order_by($record::name)
                    .get()
                    .await?
                    .into_iter()
                    .filter_map(|record| record.area_id.map(|id| (id, record.name)))
                    .collect())
            }

            async fn names_at_park(id: laravel::str::Uuid) -> laravel::Result<Vec<String>> {
                Ok($record::query()
                    .filter($record::park_id.eq(id))
                    .order_by($record::name)
                    .order_by($record::id)
                    .get()
                    .await?
                    .into_iter()
                    .map(|record| record.name)
                    .collect())
            }

            async fn lock_row(id: laravel::str::Uuid) -> laravel::Result<Option<Self>> {
                $record::query()
                    .filter($record::id.eq(id))
                    .lock_for_update()
                    .first()
                    .await
            }

            async fn find_many(
                ids: std::collections::HashSet<laravel::str::Uuid>,
            ) -> laravel::Result<Vec<Self>> {
                $record::query().find_many(ids).await
            }

            async fn delete(id: laravel::str::Uuid) -> laravel::Result<()> {
                $record::query().filter($record::id.eq(id)).delete().await?;
                Ok(())
            }

            async fn load_histories(
                ids: Vec<laravel::str::Uuid>,
            ) -> laravel::Result<
                std::collections::HashMap<laravel::str::Uuid, $crate::models::placed::Histories>,
            > {
                let mut histories = std::collections::HashMap::<
                    laravel::str::Uuid,
                    $crate::models::placed::Histories,
                >::new();
                if ids.is_empty() {
                    return Ok(histories);
                }
                for entry in $names::query()
                    .filter($names::$owner.is_in(ids.clone()))
                    .order_by($names::position)
                    .get()
                    .await?
                {
                    histories.entry(entry.$owner).or_default().names.push(
                        $crate::models::NameHistoryEntry {
                            name: entry.name,
                            first_used: $crate::models::PartialDate::read_stored(
                                entry.first_used_date,
                                entry.first_used_precision,
                            ),
                        },
                    );
                }
                for entry in $statuses::query()
                    .filter($statuses::$owner.is_in(ids))
                    .order_by($statuses::position)
                    .get()
                    .await?
                {
                    histories.entry(entry.$owner).or_default().statuses.push(
                        $crate::models::StatusHistoryEntry {
                            status: entry.status,
                            began: $crate::models::PartialDate::read_stored(
                                entry.began_date,
                                entry.began_precision,
                            ),
                        },
                    );
                }
                Ok(histories)
            }

            async fn write_histories(
                id: laravel::str::Uuid,
                names: Option<Vec<$crate::models::NameHistoryEntry>>,
                statuses: Option<Vec<$crate::models::StatusHistoryEntry>>,
            ) -> laravel::Result<()> {
                if let Some(names) = names {
                    $names::query()
                        .filter($names::$owner.eq(id))
                        .delete()
                        .await?;
                    for (position, entry) in names.into_iter().enumerate() {
                        let (first_used_date, first_used_precision) = entry
                            .first_used
                            .map($crate::models::PartialDate::to_stored)
                            .unzip();
                        laravel::model::create!($names {
                            $owner: id,
                            position: position as i32,
                            name: entry.name,
                            first_used_date,
                            first_used_precision,
                        })
                        .await?;
                    }
                }
                if let Some(statuses) = statuses {
                    $statuses::query()
                        .filter($statuses::$owner.eq(id))
                        .delete()
                        .await?;
                    for (position, entry) in statuses.into_iter().enumerate() {
                        let (began_date, began_precision) = entry
                            .began
                            .map($crate::models::PartialDate::to_stored)
                            .unzip();
                        laravel::model::create!($statuses {
                            $owner: id,
                            position: position as i32,
                            status: entry.status,
                            began_date,
                            began_precision,
                        })
                        .await?;
                    }
                }
                Ok(())
            }
        }
    };
}
pub(crate) use placed_record;

macro_rules! placed_owner {
    () => {
        const MULTI_OWNER: bool = false;

        fn owner(&self) -> $crate::models::placed::Owner {
            $crate::models::placed::Owner::park(self.park_id)
        }
    };
    (multi) => {
        const MULTI_OWNER: bool = true;

        fn owner(&self) -> $crate::models::placed::Owner {
            use $crate::models::placed::{Owner, OwnerKind};
            match (self.park_id, self.hotel_id, self.district_id) {
                (Some(id), None, None) => Owner::park(id),
                (None, Some(id), None) => Owner {
                    kind: OwnerKind::Hotel,
                    id,
                },
                (None, None, Some(id)) => Owner {
                    kind: OwnerKind::District,
                    id,
                },
                _ => unreachable!("the database requires exactly one owner"),
            }
        }
    };
}

pub(crate) use placed_owner;

#[derive(Debug, Clone, Default)]
pub(crate) struct Histories {
    pub names: Vec<NameHistoryEntry>,
    pub statuses: Vec<StatusHistoryEntry>,
}

impl AsRef<Histories> for Histories {
    fn as_ref(&self) -> &Histories {
        self
    }
}

impl Histories {
    pub fn status(&self) -> Option<ParkStatus> {
        self.statuses.last().map(|entry| entry.status)
    }
}

/// Why a save of the shared fields is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacedRefusal {
    UnknownPark,
    UnknownOwner,
    InvalidArea,
    ParkImmutable,
    EmptyNameHistory,
    BlankName(usize),
    EmptyStatusHistory,
}

/// A change to the histories of an existing record.
pub enum HistoryEdit {
    Rename(NameHistoryEntry),
    CorrectName(NameHistoryEntry),
    NameHistory(Vec<NameHistoryEntry>),
    AddStatus(StatusHistoryEntry),
    CorrectStatus(StatusHistoryEntry),
    StatusHistory(Vec<StatusHistoryEntry>),
}

/// The shared fields as a save would leave them.
pub struct Placement {
    pub(crate) owner: Owner,
    pub area_id: Option<Uuid>,
    pub names: Vec<NameHistoryEntry>,
    pub statuses: Vec<StatusHistoryEntry>,
}

pub(crate) enum OwnerChange {
    KeepPark(Uuid),
    Set(Owner),
}

impl Placement {
    pub(crate) fn of<R: Placed>(record: &R, histories: &Histories) -> Self {
        Self {
            owner: record.owner(),
            area_id: record.area_id(),
            names: histories.names.clone(),
            statuses: histories.statuses.clone(),
        }
    }

    pub(crate) fn edit(mut self, edit: HistoryEdit) -> Result<Self, PlacedRefusal> {
        match edit {
            HistoryEdit::Rename(entry) => self.names.push(entry),
            HistoryEdit::CorrectName(entry) => {
                *self
                    .names
                    .last_mut()
                    .ok_or(PlacedRefusal::EmptyNameHistory)? = entry;
            }
            HistoryEdit::NameHistory(names) => self.names = names,
            HistoryEdit::AddStatus(entry) => self.statuses.push(entry),
            HistoryEdit::CorrectStatus(entry) => {
                *self
                    .statuses
                    .last_mut()
                    .ok_or(PlacedRefusal::EmptyStatusHistory)? = entry;
            }
            HistoryEdit::StatusHistory(statuses) => self.statuses = statuses,
        }
        Ok(self)
    }

    pub(crate) fn place(
        mut self,
        owner: Option<OwnerChange>,
        area_id: Option<Option<Uuid>>,
        multi_owner: bool,
    ) -> Result<Self, PlacedRefusal> {
        match owner {
            Some(OwnerChange::KeepPark(id)) if self.owner != Owner::park(id) => {
                return Err(PlacedRefusal::ParkImmutable);
            }
            Some(OwnerChange::Set(owner)) if owner != self.owner => {
                if !multi_owner {
                    return Err(PlacedRefusal::ParkImmutable);
                }
                self.owner = owner;
                self.area_id = None;
            }
            _ => {}
        }
        self.area_id = area_id.unwrap_or(self.area_id);
        Ok(self)
    }

    /// The current name: the last in Name History. See ADR 0018.
    pub(crate) fn name(&self) -> Result<&str, PlacedRefusal> {
        self.names
            .last()
            .map(|entry| entry.name.as_str())
            .ok_or(PlacedRefusal::EmptyNameHistory)
    }

    pub(crate) fn check_names(&self) -> Result<(), PlacedRefusal> {
        match self
            .names
            .iter()
            .position(|entry| entry.name.trim().is_empty())
        {
            Some(index) => Err(PlacedRefusal::BlankName(index)),
            None => Ok(()),
        }
    }
}

/// A record as a Revision recorded it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct NamedRef {
    pub id: Uuid,
    pub name: String,
}

/// The shared fields of a kind's changes struct, to be flattened into it.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub(crate) struct PlacedChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<FieldChange<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    park: Option<FieldChange<NamedRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    owner: Option<FieldChange<NamedOwner>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    area: Option<FieldChange<NamedRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_history: Option<NameHistoryChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_history: Option<HistoryChange<StatusHistoryEntry>>,
}

impl PlacedChanges {
    /// The changes from `record`, or its creation when there is none, to `after`. Refuses a Park or Area that can't be
    /// referenced: unknown, Removed and Pending ones have no row.
    pub async fn between<R: Placed>(
        record: Option<&R>,
        before: &Histories,
        after: &Placement,
    ) -> laravel::Result<Result<Self, PlacedRefusal>> {
        let name = match after.name() {
            Ok(name) => name.to_owned(),
            Err(refusal) => return Ok(Err(refusal)),
        };
        let before_owner = record.map(Placed::owner);
        let mut park = None;
        let mut owner = None;
        if before_owner != Some(after.owner) {
            let Some(name) = after.owner.lock_name().await? else {
                return Ok(Err(if R::MULTI_OWNER {
                    PlacedRefusal::UnknownOwner
                } else {
                    PlacedRefusal::UnknownPark
                }));
            };
            if R::MULTI_OWNER {
                let from = if let Some(previous) = before_owner {
                    previous.lock_name().await?.map(|name| NamedOwner {
                        kind: previous.kind,
                        id: previous.id,
                        name,
                    })
                } else {
                    None
                };
                owner = Some(FieldChange {
                    from,
                    to: Some(NamedOwner {
                        kind: after.owner.kind,
                        id: after.owner.id,
                        name,
                    }),
                });
            } else {
                park = Some(FieldChange {
                    from: None,
                    to: Some(NamedRef {
                        id: after.owner.id,
                        name,
                    }),
                });
            }
        }
        let before_area = record.and_then(Placed::area_id);
        let area = if before_area == after.area_id {
            None
        } else {
            let to = if let Some(id) = after.area_id {
                let Some(park_id) = after.owner.park_id() else {
                    return Ok(Err(PlacedRefusal::InvalidArea));
                };
                let Some(area) = lock_area(id, park_id).await? else {
                    return Ok(Err(PlacedRefusal::InvalidArea));
                };
                Some(NamedRef {
                    id: area.id,
                    name: area.name,
                })
            } else {
                None
            };
            let from = if let Some(id) = before_area {
                Area::find(id).await?.map(|area| NamedRef {
                    id: area.id,
                    name: area.name,
                })
            } else {
                None
            };
            Some(FieldChange { from, to })
        };
        let before_name = record.map(|record| record.name().to_owned());
        Ok(Ok(Self {
            name: FieldChange::between(before_name.as_ref(), &name),
            park,
            owner,
            area,
            name_history: HistoryChange::between(&before.names, &after.names),
            status_history: HistoryChange::between(&before.statuses, &after.statuses),
        }))
    }

    pub fn is_creation(&self) -> bool {
        self.name
            .as_ref()
            .is_some_and(|name| name.from.is_none() && name.to.is_some())
    }

    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.park.is_none()
            && self.owner.is_none()
            && self.area.is_none()
            && self.name_history.is_none()
            && self.status_history.is_none()
    }

    /// The histories of `after` that these changes need written.
    pub fn histories_to_write(
        &self,
        after: Placement,
    ) -> (
        Option<Vec<NameHistoryEntry>>,
        Option<Vec<StatusHistoryEntry>>,
    ) {
        (
            self.name_history.is_some().then_some(after.names),
            self.status_history.is_some().then_some(after.statuses),
        )
    }

    /// What applying or undoing these changes would write to `record`. See ADR 0012.
    pub(super) fn plan<R: Placed>(
        &self,
        record: Option<&R>,
        before: &Histories,
        direction: Direction,
        eligible: impl Fn(&str) -> bool,
    ) -> PlacedPlan {
        let undo = direction == Direction::Undo;
        let current_name = record.map(|record| record.name().to_owned());
        let current_owner = record.map(Placed::owner);
        let current_area = record.and_then(Placed::area_id);

        let mut name = self
            .name
            .as_ref()
            .and_then(|change| planned(eligible("name"), undo, change, current_name.as_ref()))
            .flatten();
        let owner = if self.owner.is_some() {
            planned_ref(
                eligible("owner"),
                undo,
                self.owner.as_ref(),
                current_owner.as_ref(),
                NamedOwner::owner,
            )
        } else {
            planned_ref(
                eligible("park"),
                undo,
                self.park.as_ref(),
                current_owner.as_ref(),
                |park| Owner::park(park.id),
            )
        }
        .flatten();
        let area = planned_ref(
            eligible("area"),
            undo,
            self.area.as_ref(),
            current_area.as_ref(),
            |area| area.id,
        );
        let mut names = self
            .name_history
            .as_ref()
            .filter(|_| eligible("name_history"))
            .and_then(|change| {
                if undo {
                    change.reverted_from(&before.names)
                } else {
                    change.applied_to(&before.names)
                }
            });
        // See ADR 0018: the name and its history move together
        if (self.name.is_some() && name.is_none())
            || (self.name_history.is_some() && names.is_none())
        {
            name = None;
            names = None;
        }
        let statuses = self
            .status_history
            .as_ref()
            .filter(|_| eligible("status_history"))
            .and_then(|change| {
                if undo {
                    change.reverted_from(&before.statuses)
                } else {
                    change.applied_to(&before.statuses)
                }
            });
        PlacedPlan {
            name,
            owner,
            owner_field: if self.owner.is_some() {
                "owner"
            } else {
                "park"
            },
            area,
            names,
            statuses,
        }
    }
}

pub(crate) struct PlacedPlan {
    pub name: Option<String>,
    pub owner: Option<Owner>,
    owner_field: &'static str,
    pub area: Option<Option<Uuid>>,
    pub names: Option<Vec<NameHistoryEntry>>,
    pub statuses: Option<Vec<StatusHistoryEntry>>,
}

/// A field, whether the Revision changed it, and whether the plan writes it.
pub(crate) type Outcome = (&'static str, bool, bool);

impl PlacedPlan {
    pub fn outcomes(&self, changes: &PlacedChanges) -> [Outcome; 5] {
        [
            ("name", changes.name.is_some(), self.name.is_some()),
            (
                self.owner_field,
                changes.park.is_some() || changes.owner.is_some(),
                self.owner.is_some(),
            ),
            ("area", changes.area.is_some(), self.area.is_some()),
            (
                "name_history",
                changes.name_history.is_some(),
                self.names.is_some(),
            ),
            (
                "status_history",
                changes.status_history.is_some(),
                self.statuses.is_some(),
            ),
        ]
    }

    pub fn has_writes(&self) -> bool {
        self.name.is_some()
            || self.owner.is_some()
            || self.area.is_some()
            || self.names.is_some()
            || self.statuses.is_some()
    }

    pub fn owner<R: Placed>(&self, record: Option<&R>) -> Option<Owner> {
        self.owner.or_else(|| record.map(Placed::owner))
    }

    pub fn area_id<R: Placed>(&self, record: Option<&R>) -> Option<Uuid> {
        self.area
            .unwrap_or_else(|| record.and_then(Placed::area_id))
    }

    pub(super) async fn check_placement<R: Placed>(
        &mut self,
        record_type: RecordType,
        record: Option<&R>,
        direction: Direction,
        skipped: &mut Vec<String>,
    ) -> laravel::Result<()> {
        if let Some(owner) = self.owner
            && owner.lock_name().await?.is_none()
        {
            if direction != Direction::Undo {
                let kind = record_type.label();
                let owner = owner.kind.label();
                laravel::validation::invalid!(
                    revision => format!("This {kind}’s {owner} no longer exists.")
                );
            }
            self.owner = None;
            skipped.push(self.owner_field.to_owned());
        }
        if let Some(area) = self.area_id(record)
            && (self.area.is_some() || self.owner.is_some())
        {
            let belongs = match self.owner(record).and_then(Owner::park_id) {
                Some(park_id) => lock_area(area, park_id).await?.is_some(),
                None => false,
            };
            if !belongs && self.area.is_some() {
                if direction != Direction::Undo {
                    let kind = record_type.label();
                    laravel::validation::invalid!(
                        revision => format!("This {kind}’s Area no longer belongs to its Park.")
                    );
                }
                self.area = None;
                skipped.push("area".to_owned());
            }
            if !belongs
                && self.owner.is_some()
                && self.area.is_none()
                && record.and_then(Placed::area_id).is_some()
            {
                self.owner = None;
                skipped.push(self.owner_field.to_owned());
            }
        }
        Ok(())
    }
}

/// Refuses Accepting the creation of a record whose Park is gone.
pub(crate) async fn check_park_exists(
    record_type: RecordType,
    park_id: Uuid,
) -> laravel::Result<()> {
    if lock_park(park_id).await?.is_none() {
        let kind = record_type.label();
        laravel::validation::invalid!(revision => format!("This {kind}’s Park no longer exists."));
    }
    Ok(())
}

pub(super) async fn lock_park(id: Uuid) -> laravel::Result<Option<Park>> {
    Park::query()
        .filter(Park::id.eq(id))
        .shared_lock()
        .first()
        .await
}

async fn lock_area(id: Uuid, park_id: Uuid) -> laravel::Result<Option<Area>> {
    Area::query()
        .filter(Area::id.eq(id))
        .filter(Area::park_id.eq(park_id))
        .shared_lock()
        .first()
        .await
}

/// The histories of some records, and the names of their Parks and Areas.
pub(crate) struct Placements {
    pub histories: HashMap<Uuid, Histories>,
    pub parks: HashMap<Uuid, String>,
    pub hotels: HashMap<Uuid, String>,
    pub districts: HashMap<Uuid, String>,
    pub areas: HashMap<Uuid, String>,
    pub memberships: HashMap<Uuid, Vec<(Event, Occurrence)>>,
}

impl Placements {
    pub async fn load<R: Placed>(records: &[R]) -> laravel::Result<Self> {
        let histories = R::load_histories(records.iter().map(Placed::id).collect()).await?;
        let owner_ids = |kind| {
            records
                .iter()
                .map(Placed::owner)
                .filter(|owner| owner.kind == kind)
                .map(|owner| owner.id)
                .collect::<HashSet<_>>()
        };
        let area_ids: HashSet<_> = records.iter().filter_map(Placed::area_id).collect();
        let parks = Park::query()
            .find_many(owner_ids(OwnerKind::Park))
            .await?
            .into_iter()
            .map(|park| (park.id, park.name))
            .collect();
        let hotels = Hotel::query()
            .find_many(owner_ids(OwnerKind::Hotel))
            .await?
            .into_iter()
            .map(|hotel| (hotel.id, hotel.name))
            .collect();
        let districts = District::query()
            .find_many(owner_ids(OwnerKind::District))
            .await?
            .into_iter()
            .map(|district| (district.id, district.name))
            .collect();
        let areas = Area::query()
            .find_many(area_ids)
            .await?
            .into_iter()
            .map(|area| (area.id, area.name))
            .collect();
        let memberships = memberships(R::MEMBER, records.iter().map(Placed::id).collect()).await?;
        Ok(Self {
            histories,
            parks,
            hotels,
            districts,
            areas,
            memberships,
        })
    }
}
