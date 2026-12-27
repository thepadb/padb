use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;

use laravel::db::{self, Json};
use laravel::model::model;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::PartialDate;
use super::district::DistrictRevisionRecord;
use super::event::EventRevisionRecord;
use super::hotel::HotelRevisionRecord;
use super::manufacturer::ManufacturerRevisionRecord;
use super::meet_and_greet::MeetAndGreet;
use super::operator::OperatorRevisionRecord;
use super::park::ParkRevisionRecord;
use super::placed::Records;
use super::resort::ResortRevisionRecord;
use super::restaurant::Restaurant;
use super::ride::Ride;
use super::ride_model::RideModelRevisionRecord;
use super::shop::Shop;
use super::show::Show;
use super::walk_through::WalkThrough;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Enum, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecordType {
    Park,
    Resort,
    Hotel,
    District,
    Manufacturer,
    Ride,
    RideModel,
    Operator,
    Show,
    MeetAndGreet,
    WalkThrough,
    Restaurant,
    Shop,
    Event,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Enum, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RevisionState {
    #[default]
    Pending,
    Accepted,
    Rejected,
}

#[model]
pub struct Change {
    pub id: i64,
    pub record_type: RecordType,
    pub record_id: Uuid,
    // The database fills `transaction_id`, which no model type can read.
    pub changed_at: Timestamp,
}

#[model]
pub struct Revision {
    pub id: Uuid,
    pub record_type: RecordType,
    pub record_id: Uuid,
    pub contributor_id: i64,
    // See ADR 0012.
    pub changes: Json<Map<String, Value>>,
    pub schema_version: i32,
    pub created_at: Timestamp,
    pub accepted_at: Option<Timestamp>,
    pub accepted_by: Option<i64>,
    pub rejected_at: Option<Timestamp>,
    pub rejected_by: Option<i64>,
    pub rejected_reason: Option<String>,
    pub erased_at: Option<Timestamp>,
    pub erased_by: Option<i64>,
    #[default]
    pub superseded_fields: Json<Vec<String>>,
    #[default]
    pub kept_fields: Json<Vec<String>>,
    #[default]
    pub rejected_with_record: bool,
    #[default]
    pub counts_as_rejection: bool,
    #[default]
    pub state: RevisionState,
}

pub(crate) type RecordKey = (RecordType, Uuid);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Apply,
    Undo,
}

pub(super) type RecordQuery<'a, T> = Pin<Box<dyn Future<Output = laravel::Result<T>> + Send + 'a>>;

// See ADR 0012.
pub(super) trait RevisionRecord: Sync {
    fn label(&self) -> &'static str;
    fn key(&self) -> &'static str;
    fn describe(&self, revision: &Revision) -> laravel::Result<RevisionDescription>;
    fn lock(&self, id: Uuid) -> RecordQuery<'_, Box<dyn LockedRecord>>;
    fn remove(&self, id: Uuid) -> RecordQuery<'_, ()>;
    fn names(&self, ids: HashSet<Uuid>) -> RecordQuery<'_, HashMap<Uuid, String>>;
    fn current(&self, ids: HashSet<Uuid>)
    -> RecordQuery<'_, HashMap<Uuid, Box<dyn CurrentRecord>>>;
    fn preview_creation(
        &self,
        revision: &Revision,
        since: &[String],
    ) -> laravel::Result<Vec<String>>;
}

pub(crate) struct RevisionDescription {
    pub creation: bool,
    pub proposed_name: Option<String>,
    pub changes: Value,
}

pub(crate) trait CurrentRecord: Send + Sync {
    fn name(&self) -> &str;
    fn resource(&self) -> laravel::Result<Value>;
    fn preview(&self, revision: &Revision, since: &[String]) -> laravel::Result<Vec<String>>;
}

pub(super) trait LockedRecord: Send {
    fn exists(&self) -> bool;
    fn apply<'a>(
        self: Box<Self>,
        revision: &'a Revision,
        since: &'a [String],
        direction: Direction,
    ) -> RecordQuery<'a, Vec<String>>;
}

impl RecordType {
    pub const ALL: [Self; 14] = [
        Self::Park,
        Self::Resort,
        Self::Hotel,
        Self::District,
        Self::Manufacturer,
        Self::Ride,
        Self::RideModel,
        Self::Operator,
        Self::Show,
        Self::MeetAndGreet,
        Self::WalkThrough,
        Self::Restaurant,
        Self::Shop,
        Self::Event,
    ];

    pub fn as_str(self) -> &'static str {
        self.handler().key()
    }

    pub fn dump_file_stem(self) -> &'static str {
        match self {
            Self::Park => "parks",
            Self::Resort => "resorts",
            Self::Hotel => "hotels",
            Self::District => "districts",
            Self::Manufacturer => "manufacturers",
            Self::Ride => "rides",
            Self::RideModel => "ride_models",
            Self::Operator => "operators",
            Self::Show => "shows",
            Self::MeetAndGreet => "meet_and_greets",
            Self::WalkThrough => "walk_throughs",
            Self::Restaurant => "restaurants",
            Self::Shop => "shops",
            Self::Event => "events",
        }
    }

    fn handler(self) -> &'static dyn RevisionRecord {
        match self {
            Self::Park => &ParkRevisionRecord,
            Self::Resort => &ResortRevisionRecord,
            Self::Hotel => &HotelRevisionRecord,
            Self::District => &DistrictRevisionRecord,
            Self::Manufacturer => &ManufacturerRevisionRecord,
            Self::Ride => &Records::<Ride>(PhantomData),
            Self::RideModel => &RideModelRevisionRecord,
            Self::Operator => &OperatorRevisionRecord,
            Self::Show => &Records::<Show>(PhantomData),
            Self::MeetAndGreet => &Records::<MeetAndGreet>(PhantomData),
            Self::WalkThrough => &Records::<WalkThrough>(PhantomData),
            Self::Restaurant => &Records::<Restaurant>(PhantomData),
            Self::Shop => &Records::<Shop>(PhantomData),
            Self::Event => &EventRevisionRecord,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        self.handler().label()
    }

    // See ADR 0012 and ADR 0024.
    pub(super) async fn lock(self, id: Uuid) -> laravel::Result<Box<dyn LockedRecord>> {
        let key = format!("padb:{}:{id}", self.handler().key());
        db::query!("SELECT pg_advisory_xact_lock(hashtextextended({key}, 0))")
            .statement()
            .await?;
        self.handler().lock(id).await
    }

    pub(super) async fn remove(self, id: Uuid) -> laravel::Result<()> {
        self.handler().remove(id).await
    }

    pub(crate) async fn record_change(self, id: Uuid) -> laravel::Result<()> {
        laravel::model::create!(Change {
            record_type: self,
            record_id: id,
            changed_at: laravel::now()
        })
        .await?;
        Ok(())
    }

    pub(crate) async fn current_names(
        keys: impl IntoIterator<Item = RecordKey>,
    ) -> laravel::Result<HashMap<RecordKey, String>> {
        let mut names = HashMap::new();
        for (record_type, ids) in group_records(keys) {
            for (id, name) in record_type.handler().names(ids).await? {
                names.insert((record_type, id), name);
            }
        }
        Ok(names)
    }

    pub(crate) async fn current_records(
        keys: impl IntoIterator<Item = RecordKey>,
    ) -> laravel::Result<HashMap<RecordKey, Box<dyn CurrentRecord>>> {
        let mut records = HashMap::new();
        for (record_type, ids) in group_records(keys) {
            for (id, record) in record_type.handler().current(ids).await? {
                records.insert((record_type, id), record);
            }
        }
        Ok(records)
    }
}

fn group_records(keys: impl IntoIterator<Item = RecordKey>) -> HashMap<RecordType, HashSet<Uuid>> {
    let mut groups = HashMap::<RecordType, HashSet<Uuid>>::new();
    for (record_type, id) in keys {
        groups.entry(record_type).or_default().insert(id);
    }
    groups
}

impl Revision {
    pub(crate) fn record_key(&self) -> RecordKey {
        (self.record_type, self.record_id)
    }

    pub(crate) fn describe(&self) -> laravel::Result<RevisionDescription> {
        self.record_type.handler().describe(self)
    }

    pub(crate) fn preview_skipped(
        &self,
        current: Option<&dyn CurrentRecord>,
        since: &[String],
    ) -> laravel::Result<Vec<String>> {
        match current {
            Some(record) => record.preview(self, since),
            None => self.record_type.handler().preview_creation(self, since),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct FieldChange<T> {
    pub from: Option<T>,
    pub to: Option<T>,
}

impl<T: Eq + Clone> FieldChange<T> {
    pub fn between(from: Option<&T>, to: &T) -> Option<Self> {
        (from != Some(to)).then(|| Self {
            from: from.cloned(),
            to: Some(to.clone()),
        })
    }
}

/// The value a change leaves a field at, or none when it isn't eligible or the field has moved on. See ADR 0012.
pub(super) fn planned<T: Eq + Clone>(
    eligible: bool,
    undo: bool,
    change: &FieldChange<T>,
    current: Option<&T>,
) -> Option<Option<T>> {
    let (from, to) = if undo {
        (&change.to, &change.from)
    } else {
        (&change.from, &change.to)
    };
    (eligible && current == from.as_ref()).then(|| to.clone())
}

/// [`planned`] for a change that recorded more than the ID it stores.
pub(super) fn planned_ref<T, I: Eq + Clone>(
    eligible: bool,
    undo: bool,
    change: Option<&FieldChange<T>>,
    current: Option<&I>,
    id: impl Fn(&T) -> I,
) -> Option<Option<I>> {
    change.and_then(|change| {
        let ids = FieldChange {
            from: change.from.as_ref().map(&id),
            to: change.to.as_ref().map(&id),
        };
        planned(eligible, undo, &ids, current)
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NameHistoryEntry {
    pub name: String,
    pub first_used: Option<PartialDate>,
}

/// A history entry at its position, as added or removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryAt<E> {
    pub position: i32,
    #[serde(flatten)]
    pub entry: E,
}

/// A history entry that changed, at its position after the save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryChange<E> {
    pub position: i32,
    pub from: E,
    pub to: E,
}

/// How a save changed a Name History.
pub type NameHistoryChange = HistoryChange<NameHistoryEntry>;

/// How a save changed a history saved whole, such as Status History. Its entries have no IDs, so the lists are matched by their longest run of unchanged entries in order. See ADR 0012
///
/// Removed entries are at their positions before the save; added and changed entries at their positions after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryChange<E> {
    /// Left out when empty
    #[serde(default = "Vec::new", skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<EntryAt<E>>,
    /// Left out when empty
    #[serde(default = "Vec::new", skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<EntryAt<E>>,
    /// Left out when empty
    #[serde(default = "Vec::new", skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<EntryChange<E>>,
}

// By hand, so entries need not have a default themselves
impl<E> Default for HistoryChange<E> {
    fn default() -> Self {
        Self {
            added: Vec::new(),
            removed: Vec::new(),
            changed: Vec::new(),
        }
    }
}

impl<E: Clone + PartialEq> HistoryChange<E> {
    /// The change from `from` to `to`, or none if they are equal.
    pub fn between(from: &[E], to: &[E]) -> Option<Self> {
        // longest[i][j]: how many entries `from[i..]` and `to[j..]` have in common, in order
        let mut longest = vec![vec![0_usize; to.len() + 1]; from.len() + 1];
        for i in (0..from.len()).rev() {
            for j in (0..to.len()).rev() {
                longest[i][j] = if from[i] == to[j] {
                    longest[i + 1][j + 1] + 1
                } else {
                    longest[i + 1][j].max(longest[i][j + 1])
                };
            }
        }

        let mut change = Self::default();
        // Entries removed and added since the last unchanged entry; paired up, they are changes
        let (mut removed, mut added) = (Vec::new(), Vec::new());
        let (mut i, mut j) = (0, 0);
        while i < from.len() || j < to.len() {
            if i < from.len() && j < to.len() && from[i] == to[j] {
                change.record(from, to, &mut removed, &mut added);
                i += 1;
                j += 1;
            } else if j < to.len() && (i == from.len() || longest[i][j + 1] >= longest[i + 1][j]) {
                added.push(j);
                j += 1;
            } else {
                removed.push(i);
                i += 1;
            }
        }
        change.record(from, to, &mut removed, &mut added);

        let unchanged =
            change.added.is_empty() && change.removed.is_empty() && change.changed.is_empty();
        (!unchanged).then_some(change)
    }

    /// The history this change makes of `current`, or none if `current` doesn't fit it: an entry it removes or changes
    /// isn't there, or a position it names is past the end. A history that fits may still differ from the one it was
    /// worked out against, in entries it left unchanged.
    pub fn applied_to(&self, current: &[E]) -> Option<Vec<E>> {
        let at = |entries: &[EntryAt<E>], position| {
            entries
                .iter()
                .find(|entry| entry.position == position)
                .map(|entry| entry.entry.clone())
        };
        let removed_fit = self.removed.iter().all(|removed| {
            usize::try_from(removed.position)
                .ok()
                .and_then(|index| current.get(index))
                .is_some_and(|entry| *entry == removed.entry)
        });
        if !removed_fit {
            return None;
        }
        // Unchanged and changed entries keep their order, so fill the positions not added
        let mut kept = current
            .iter()
            .enumerate()
            .filter(|&(index, _)| at(&self.removed, self::position(index)).is_none())
            .map(|(_, entry)| entry);
        let length = (current.len() + self.added.len()).checked_sub(self.removed.len())?;
        let history = (0..length)
            .map(self::position)
            .map(|position| {
                if let Some(added) = at(&self.added, position) {
                    return Some(added);
                }
                let kept = kept.next()?;
                match self
                    .changed
                    .iter()
                    .find(|change| change.position == position)
                {
                    Some(change) if change.from == *kept => Some(change.to.clone()),
                    Some(_) => None,
                    None => Some(kept.clone()),
                }
            })
            .collect::<Option<Vec<E>>>()?;
        // Every position named was filled
        let named = self
            .added
            .iter()
            .map(|entry| entry.position)
            .chain(self.changed.iter().map(|change| change.position));
        named
            .into_iter()
            .all(|position| usize::try_from(position).is_ok_and(|index| index < length))
            .then_some(history)
    }

    /// The history `after` was before this change, or none if `after` isn't as this change left it: an entry it added or
    /// changed isn't there as it left it, or a position it names is past the end. Undoes `applied_to`. See ADR 0012
    pub fn reverted_from(&self, after: &[E]) -> Option<Vec<E>> {
        let at = |entries: &[EntryAt<E>], position| {
            entries
                .iter()
                .find(|entry| entry.position == position)
                .map(|entry| entry.entry.clone())
        };
        let entry_after = |position: i32| {
            usize::try_from(position)
                .ok()
                .and_then(|index| after.get(index))
        };
        let left_as_made = self
            .added
            .iter()
            .all(|added| entry_after(added.position) == Some(&added.entry))
            && self
                .changed
                .iter()
                .all(|change| entry_after(change.position) == Some(&change.to));
        if !left_as_made {
            return None;
        }
        // Entries not added keep their order, changed ones as they were, so fill the positions not removed
        let mut kept = after
            .iter()
            .enumerate()
            .filter(|&(index, _)| at(&self.added, self::position(index)).is_none())
            .map(|(index, entry)| {
                self.changed
                    .iter()
                    .find(|change| change.position == self::position(index))
                    .map_or_else(|| entry.clone(), |change| change.from.clone())
            });
        let length = (after.len() + self.removed.len()).checked_sub(self.added.len())?;
        let history = (0..length)
            .map(self::position)
            .map(|position| at(&self.removed, position).or_else(|| kept.next()))
            .collect::<Option<Vec<E>>>()?;
        // Every entry kept, and every position removed from, was used
        let removed_fit = self
            .removed
            .iter()
            .all(|removed| usize::try_from(removed.position).is_ok_and(|index| index < length));
        (kept.next().is_none() && removed_fit).then_some(history)
    }

    /// Records the positions `removed` from `from` and `added` to `to` between two unchanged entries, pairing them in order as changes.
    fn record(&mut self, from: &[E], to: &[E], removed: &mut Vec<usize>, added: &mut Vec<usize>) {
        let paired = removed.len().min(added.len());
        for (&before, &after) in removed.iter().zip(added.iter()) {
            self.changed.push(EntryChange {
                position: position(after),
                from: from[before].clone(),
                to: to[after].clone(),
            });
        }
        for &before in &removed[paired..] {
            self.removed.push(EntryAt {
                position: position(before),
                entry: from[before].clone(),
            });
        }
        for &after in &added[paired..] {
            self.added.push(EntryAt {
                position: position(after),
                entry: to[after].clone(),
            });
        }
        removed.clear();
        added.clear();
    }
}

fn position(index: usize) -> i32 {
    i32::try_from(index).expect("histories fit in i32 positions")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn history_changes_read_back_as_written() {
        let change = json!({
            "added": [{ "position": 2, "name": "Alton Towers Resort", "first_used": null }],
            "removed": [{ "position": 0, "name": "Alton Park", "first_used": "1924" }],
            "changed": [{
                "position": 1,
                "from": { "name": "Alton Towers", "first_used": "1980" },
                "to": { "name": "Alton Towers", "first_used": "1980-04" },
            }],
        });
        let read: NameHistoryChange = serde_json::from_value(change.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), change);
    }

    #[test]
    fn a_history_change_applied_to_its_from_gives_its_to() {
        let cases: &[(&[char], &[char])] = &[
            (&[], &['a']),
            (&['a'], &[]),
            (&['a', 'b', 'c'], &['a', 'c']),
            (&['a', 'c'], &['a', 'b', 'c']),
            (&['a', 'b', 'c'], &['x', 'b', 'y']),
            (&['a', 'b'], &['b', 'a']),
            (&['a', 'b', 'c', 'd'], &['d', 'x', 'b', 'y', 'z']),
            (&['a', 'a', 'b'], &['b', 'a']),
        ];
        for &(from, to) in cases {
            let change = HistoryChange::between(from, to).unwrap();
            assert_eq!(
                change.applied_to(from),
                Some(to.to_vec()),
                "{from:?} -> {to:?}"
            );
        }
    }

    #[test]
    fn a_history_change_reverted_from_its_to_gives_its_from() {
        let cases: &[(&[char], &[char])] = &[
            (&[], &['a']),
            (&['a'], &[]),
            (&['a', 'b', 'c'], &['a', 'c']),
            (&['a', 'c'], &['a', 'b', 'c']),
            (&['a', 'b', 'c'], &['x', 'b', 'y']),
            (&['a', 'b'], &['b', 'a']),
            (&['a', 'b', 'c', 'd'], &['d', 'x', 'b', 'y', 'z']),
            (&['a', 'a', 'b'], &['b', 'a']),
        ];
        for &(from, to) in cases {
            let change = HistoryChange::between(from, to).unwrap();
            assert_eq!(
                change.reverted_from(to),
                Some(from.to_vec()),
                "{from:?} -> {to:?}"
            );
        }
    }

    #[test]
    fn a_history_change_does_not_revert_a_history_it_does_not_fit() {
        let change = HistoryChange::between(&['a', 'b', 'c'], &['a', 'x', 'c', 'd']).unwrap();
        // An entry it added or changed isn't there as it left it
        assert_eq!(change.reverted_from(&['a', 'y', 'c', 'd']), None);
        assert_eq!(change.reverted_from(&['a', 'x', 'c', 'e']), None);
        // Too short for the positions it names
        assert_eq!(change.reverted_from(&['a', 'x']), None);
        assert_eq!(change.reverted_from(&[]), None);
    }

    #[test]
    fn a_history_change_does_not_apply_to_a_history_it_does_not_fit() {
        let change = HistoryChange::between(&['a', 'b', 'c'], &['a', 'x', 'c', 'd']).unwrap();
        // An entry added, removed or changed where the change removes or changes one
        assert_eq!(change.applied_to(&['z', 'a', 'b', 'c']), None);
        assert_eq!(change.applied_to(&['a', 'c']), None);
        assert_eq!(change.applied_to(&['a', 'y', 'c']), None);
        assert_eq!(change.applied_to(&[]), None);
        // Where it adds one past the end
        let added = HistoryChange::between(&['a'], &['a', 'b']).unwrap();
        assert_eq!(added.applied_to(&[]), None);
    }
}
