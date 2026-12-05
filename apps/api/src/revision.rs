//! Revisions: their IDs and states, and their typed content. See ADR 0012

use std::fmt;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::area::AreasChange;
use crate::contributor::ContributorId;
use crate::country::Country;
use crate::error::ApiError;
use crate::name_history::NameHistoryEntry;
use crate::park_name::ParkName;
use crate::status_history::StatusHistoryEntry;

/// A Revision's ID. See ADR 0008
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct RevisionId(Uuid);

impl RevisionId {
    pub fn parse(id: &str) -> Result<Self, uuid::Error> {
        Uuid::parse_str(id).map(Self)
    }
}

impl From<Uuid> for RevisionId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

/// How a public list of Revisions is paged. Read as text so a bad value gets a JSON error. See ADR 0014
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RevisionPaging {
    /// The `next` cursor from the previous page; leave out for the first page
    pub after: Option<String>,
    /// How many Revisions to return
    // utoipa takes only literals here; they match MAX_LIMIT and DEFAULT_LIMIT
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, default = 50)]
    pub limit: Option<String>,
}

/// How many Revisions a page holds when no `limit` is given.
pub const DEFAULT_LIMIT: i64 = 50;
/// The most Revisions a page may hold.
pub const MAX_LIMIT: i64 = 100;

/// The Revision a page of Revisions starts after, from its `after` cursor: the last listed Revision's ID, which orders
/// by creation (ADR 0008). Refused if it can't be read.
pub fn cursor(after: Option<String>) -> Result<Option<RevisionId>, ApiError> {
    after
        .map(|cursor| {
            RevisionId::parse(&cursor)
                .map_err(|_| ApiError::BadRequest(format!("{cursor:?} is not a cursor")))
        })
        .transpose()
}

/// How many Revisions a page holds, from its `limit`. Refused if it can't be read or is out of range.
pub fn limit(limit: Option<String>) -> Result<i64, ApiError> {
    match limit {
        None => Ok(DEFAULT_LIMIT),
        Some(limit) => limit
            .parse()
            .ok()
            .filter(|limit| (1..=MAX_LIMIT).contains(limit))
            .ok_or_else(|| {
                ApiError::BadRequest(format!(
                    "limit must be a whole number from 1 to {MAX_LIMIT}, not {limit:?}"
                ))
            }),
    }
}

/// Refuses a Revision `id` stored as a `schema_version` this API can't read as `ParkChanges`.
pub fn check_schema(id: RevisionId, schema_version: i32) -> Result<(), ApiError> {
    if schema_version != ParkChanges::SCHEMA_VERSION {
        return Err(ApiError::Internal(format!(
            "Revision {id} has schema version {schema_version}, not {}",
            ParkChanges::SCHEMA_VERSION
        )));
    }
    Ok(())
}

impl fmt::Display for RevisionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The kind of record a Revision saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "record_type", rename_all = "snake_case")]
pub enum RecordType {
    Park,
}

/// The record a Revision saves.
#[derive(Debug, Serialize, ToSchema)]
pub struct RevisionRecord {
    #[serde(rename = "type")]
    pub record_type: RecordType,
    pub id: Uuid,
    /// Its name now; with no current record, such as a Pending creation, the name this Revision gave it, if it gave one
    #[schema(required)]
    pub name: Option<String>,
}

/// Where a Revision is in review. A Rejected one may have been Accepted first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RevisionState {
    /// Awaiting review: it changes nothing anyone else sees
    Pending,
    /// Applied, by a Moderator or automatically
    Accepted,
    /// Never applied, or set back
    Rejected,
}

impl RevisionState {
    /// As `revision.state` stores it, worked out from when it was Accepted and Rejected
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
        }
    }
}

impl std::str::FromStr for RevisionState {
    type Err = String;

    fn from_str(state: &str) -> Result<Self, Self::Err> {
        [Self::Pending, Self::Accepted, Self::Rejected]
            .into_iter()
            .find(|known| known.as_str() == state)
            .ok_or_else(|| format!("state must be pending, accepted or rejected, not {state:?}"))
    }
}

/// A Revision as anyone may read it, the same in every list of them: who saved it, when, and what review made of it,
/// but not what it changed. See ADR 0012
#[derive(Debug, Serialize, ToSchema)]
pub struct Revision {
    /// UUIDv7. See ADR 0008
    #[schema(value_type = Uuid)]
    pub id: RevisionId,
    /// The record it saves. Named only while its content stands: null once erased by an Admin Delete
    pub record: RevisionRecord,
    /// Its Contributor's username, `deleted-…` for a deleted account
    pub author: String,
    /// When it was saved, in UTC, e.g. `2026-12-03T10:15:00Z`
    pub created_at: String,
    pub state: RevisionState,
    /// Whether its author Rejected it themselves while it was Pending, so it counts against no one
    pub withdrawn: bool,
    /// Why it was Rejected, if a reason was given; public. Once erased by an Admin Delete, the Delete's reason, if any
    #[schema(required)]
    pub rejected_reason: Option<String>,
    /// Fields not applied on Accepting, as a later Revision had already changed them
    pub superseded_fields: Vec<String>,
    /// When an Admin Delete of its record erased its content, in UTC; null unless erased. See ADR 0003
    #[schema(required)]
    pub erased_at: Option<String>,
    /// The username of the Admin whose Delete erased its content; null unless erased. See ADR 0003
    #[schema(required)]
    pub erased_by: Option<String>,
}

/// One page of Revisions, newest first.
#[derive(Debug, Serialize, ToSchema)]
pub struct RevisionPage {
    pub revisions: Vec<Revision>,
    /// Opaque; pass back as `after` for the next page. Null on the last page
    #[schema(required)]
    pub next: Option<String>,
}

/// A record, by its type and ID.
#[derive(Debug, Clone, Copy)]
pub struct RecordKey {
    pub record_type: RecordType,
    pub id: Uuid,
}

/// Which Revisions a list holds. Each has a query of its own, so each uses its own index.
#[derive(Debug)]
pub enum RevisionList {
    /// Those `author` saved, of every record type: "Your Revisions", narrowed to the record with ID `record_id` and
    /// to `state` when given
    ByAuthor {
        author: ContributorId,
        record_id: Option<Uuid>,
        state: Option<RevisionState>,
    },
    /// Those a Contributor saved, as their public profile lists them: of records ever public only, leaving out those
    /// never Accepted, such as a Pending creation's, as their histories answer `404`
    OnProfile(ContributorId),
    /// Every Revision of one record: its history
    OfRecord(RecordKey),
}

/// A Revision as stored, read by every list of them, so all give it the same public shape.
struct RevisionRow {
    id: RevisionId,
    record_type: RecordType,
    record_id: Uuid,
    record_name: Option<String>,
    author: String,
    created_at: String,
    state: String,
    withdrawn: bool,
    rejected_reason: Option<String>,
    superseded_fields: Vec<String>,
    erased_at: Option<String>,
    erased_by: Option<String>,
}

impl TryFrom<RevisionRow> for Revision {
    type Error = ApiError;

    fn try_from(row: RevisionRow) -> Result<Self, ApiError> {
        Ok(Self {
            id: row.id,
            record: RevisionRecord {
                record_type: row.record_type,
                id: row.record_id,
                name: row.record_name,
            },
            author: row.author,
            created_at: row.created_at,
            state: row.state.parse().map_err(ApiError::Internal)?,
            withdrawn: row.withdrawn,
            rejected_reason: row.rejected_reason,
            superseded_fields: row.superseded_fields,
            erased_at: row.erased_at,
            erased_by: row.erased_by,
        })
    }
}

/// A page of the Revisions in `list`, newest first, after the Revision `after`, of at most `limit`. Every list of
/// Revisions anyone reads goes through here, so they share one shape. Pages by ID, which orders by creation
/// (ADR 0008), so a page stays the same while new Revisions land. See ADR 0012 and ADR 0014
pub async fn list(
    db: &PgPool,
    list: RevisionList,
    after: Option<RevisionId>,
    limit: i64,
) -> Result<RevisionPage, ApiError> {
    // One more than the page holds, to learn whether another page follows. A record with no current row, such as a
    // Pending creation's, is named from the Revision. An erased Revision is never named, and gives the Delete's
    // reason, kept on its record's creation. The queries select the same columns. See ADR 0003
    let mut rows = match list {
        RevisionList::ByAuthor {
            author,
            record_id,
            state,
        } => {
            sqlx::query_as!(
                RevisionRow,
                r#"SELECT r.id AS "id: RevisionId", r.record_type AS "record_type: RecordType", r.record_id,
             CASE WHEN r.erased_at IS NULL THEN coalesce(p.name, r.changes -> 'name' ->> 'to') END AS record_name,
             author.username AS author,
             to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!",
             r.state,
             r.accepted_at IS NULL AND r.rejected_by IS NOT DISTINCT FROM r.contributor_id
                 AND NOT r.rejected_with_record AS "withdrawn!",
             CASE WHEN r.erased_at IS NULL THEN r.rejected_reason ELSE (
                 SELECT creation.rejected_reason FROM revision creation
                 WHERE creation.record_type = r.record_type AND creation.record_id = r.record_id
                 ORDER BY creation.id LIMIT 1
             ) END AS rejected_reason,
             r.superseded_fields,
             to_char(r.erased_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS erased_at,
             eraser.username AS "erased_by?"
         FROM revision r
         JOIN contributor author ON author.id = r.contributor_id
         LEFT JOIN contributor eraser ON eraser.id = r.erased_by
         LEFT JOIN park p ON r.record_type = 'park' AND p.id = r.record_id
         WHERE r.contributor_id = $1
             AND ($2::uuid IS NULL OR r.record_id = $2)
             AND ($3::text IS NULL OR r.state = $3)
             AND ($4::uuid IS NULL OR r.id < $4)
         ORDER BY r.id DESC
         LIMIT $5"#,
                author as _,
                record_id,
                state.map(RevisionState::as_str),
                after as _,
                limit + 1,
            )
            .fetch_all(db)
            .await?
        }
        RevisionList::OnProfile(author) => {
            sqlx::query_as!(
                RevisionRow,
                r#"SELECT r.id AS "id: RevisionId", r.record_type AS "record_type: RecordType", r.record_id,
             CASE WHEN r.erased_at IS NULL THEN coalesce(p.name, r.changes -> 'name' ->> 'to') END AS record_name,
             author.username AS author,
             to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!",
             r.state,
             r.accepted_at IS NULL AND r.rejected_by IS NOT DISTINCT FROM r.contributor_id
                 AND NOT r.rejected_with_record AS "withdrawn!",
             CASE WHEN r.erased_at IS NULL THEN r.rejected_reason ELSE (
                 SELECT creation.rejected_reason FROM revision creation
                 WHERE creation.record_type = r.record_type AND creation.record_id = r.record_id
                 ORDER BY creation.id LIMIT 1
             ) END AS rejected_reason,
             r.superseded_fields,
             to_char(r.erased_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS erased_at,
             eraser.username AS "erased_by?"
         FROM revision r
         JOIN contributor author ON author.id = r.contributor_id
         LEFT JOIN contributor eraser ON eraser.id = r.erased_by
         LEFT JOIN park p ON r.record_type = 'park' AND p.id = r.record_id
         WHERE r.contributor_id = $1
             AND ($2::uuid IS NULL OR r.id < $2)
             AND EXISTS (
                 SELECT FROM revision accepted
                 WHERE accepted.record_type = r.record_type AND accepted.record_id = r.record_id
                     AND accepted.accepted_at IS NOT NULL
             )
         ORDER BY r.id DESC
         LIMIT $3"#,
                author as _,
                after as _,
                limit + 1,
            )
            .fetch_all(db)
            .await?
        }
        RevisionList::OfRecord(record) => {
            sqlx::query_as!(
                RevisionRow,
                r#"SELECT r.id AS "id: RevisionId", r.record_type AS "record_type: RecordType", r.record_id,
             CASE WHEN r.erased_at IS NULL THEN coalesce(p.name, r.changes -> 'name' ->> 'to') END AS record_name,
             author.username AS author,
             to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "created_at!",
             r.state,
             r.accepted_at IS NULL AND r.rejected_by IS NOT DISTINCT FROM r.contributor_id
                 AND NOT r.rejected_with_record AS "withdrawn!",
             CASE WHEN r.erased_at IS NULL THEN r.rejected_reason ELSE (
                 SELECT creation.rejected_reason FROM revision creation
                 WHERE creation.record_type = r.record_type AND creation.record_id = r.record_id
                 ORDER BY creation.id LIMIT 1
             ) END AS rejected_reason,
             r.superseded_fields,
             to_char(r.erased_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS erased_at,
             eraser.username AS "erased_by?"
         FROM revision r
         JOIN contributor author ON author.id = r.contributor_id
         LEFT JOIN contributor eraser ON eraser.id = r.erased_by
         LEFT JOIN park p ON r.record_type = 'park' AND p.id = r.record_id
         WHERE r.record_type = $1 AND r.record_id = $2
             AND ($3::uuid IS NULL OR r.id < $3)
         ORDER BY r.id DESC
         LIMIT $4"#,
                record.record_type as _,
                record.id,
                after as _,
                limit + 1,
            )
            .fetch_all(db)
            .await?
        }
    };
    let next = if rows.len() as i64 > limit {
        rows.truncate(limit as usize);
        rows.last().map(|revision| revision.id.to_string())
    } else {
        None
    };
    let revisions = rows
        .into_iter()
        .map(Revision::try_from)
        .collect::<Result<_, _>>()?;
    Ok(RevisionPage { revisions, next })
}

/// A save kept as a Pending Revision rather than applied, as a Contributor in review's saves are. See ADR 0013
#[derive(Debug, Serialize, ToSchema)]
pub struct PendingRevision {
    /// UUIDv7. See ADR 0008
    #[schema(value_type = Uuid)]
    pub id: RevisionId,
    /// Always `pending`
    pub state: RevisionState,
}

/// One changed field: its value before the save and after. `from` is null on creation.
// utoipa drops `Option`'s null for a type parameter, so schemas give `T` as an `Option` itself, e.g. `FieldChange<Option<String>>`
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct FieldChange<T> {
    #[schema(required)]
    pub from: Option<T>,
    #[schema(required)]
    pub to: Option<T>,
}

impl<T> FieldChange<T> {
    pub fn created(value: T) -> Self {
        Self {
            from: None,
            to: Some(value),
        }
    }
}

impl<T: Clone> FieldChange<T> {
    /// The change that undoes this one, from its `to` back to its `from`.
    pub fn reversed(&self) -> Self {
        Self {
            from: self.to.clone(),
            to: self.from.clone(),
        }
    }

    /// The field's value after `change`: its `to` if it changed, otherwise `current`.
    pub fn value_after(change: &Option<Self>, current: Option<&T>) -> Option<T> {
        match change {
            Some(change) => change.to.clone(),
            None => current.cloned(),
        }
    }
}

impl<T: Clone + PartialEq> FieldChange<T> {
    /// How a save that sent `sent` (none when left out) changes a field whose value is `current` (none for a new record), or none if it does not.
    pub fn sent(current: Option<&T>, sent: Option<T>) -> Option<Self> {
        let sent = sent?;
        match current {
            Some(current) => Self::between(current.clone(), sent),
            None => Some(Self::created(sent)),
        }
    }
}

impl<T: PartialEq> FieldChange<T> {
    /// The change from `from` to `to`, or none if they are equal.
    pub fn between(from: T, to: T) -> Option<Self> {
        (from != to).then(|| Self {
            from: Some(from),
            to: Some(to),
        })
    }
}

/// Only the Park fields a save changed, each left out when it didn't. Bump `SCHEMA_VERSION` when a field is renamed or reshaped.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ParkChanges {
    /// Original Name, copied from the last entry of its Name History. See ADR 0018
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<FieldChange<Option<String>>>)]
    pub name: Option<FieldChange<ParkName>>,
    /// ISO 3166-1 alpha-2 country code
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<FieldChange<Option<String>>>)]
    pub country: Option<FieldChange<Country>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<HistoryChange<StatusHistoryEntry>>)]
    pub status_history: Option<StatusHistoryChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<HistoryChange<NameHistoryEntry>>)]
    pub name_history: Option<NameHistoryChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub areas: Option<AreasChange>,
}

impl ParkChanges {
    /// Leaves out each of `fields`, named as their keys, as `superseded_fields` stores them.
    pub fn leave_out(&mut self, fields: &[String]) {
        macro_rules! leave_out {
            ($($field:ident),*) => {$(
                if fields.iter().any(|field| field == stringify!($field)) {
                    self.$field = None;
                }
            )*};
        }
        leave_out!(name, country, status_history, name_history, areas);
    }
}

impl ParkChanges {
    pub const SCHEMA_VERSION: i32 = 1;

    /// Whether the save changed no field.
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.country.is_none()
            && self.status_history.is_none()
            && self.name_history.is_none()
            && self.areas.is_none()
    }
}

/// A history entry at its position, as added or removed.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct EntryAt<E> {
    pub position: i32,
    #[serde(flatten)]
    pub entry: E,
}

/// A history entry that changed, at its position after the save.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct EntryChange<E> {
    pub position: i32,
    pub from: E,
    pub to: E,
}

/// How a save changed a Status History.
pub type StatusHistoryChange = HistoryChange<StatusHistoryEntry>;
/// How a save changed a Name History.
pub type NameHistoryChange = HistoryChange<NameHistoryEntry>;

/// How a save changed a history saved whole, such as Status History. Its entries have no IDs, so the lists are matched by their longest run of unchanged entries in order. See ADR 0012
///
/// Removed entries are at their positions before the save; added and changed entries at their positions after it.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct HistoryChange<E> {
    /// Left out when empty
    #[serde(default = "Vec::new", skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub added: Vec<EntryAt<E>>,
    /// Left out when empty
    #[serde(default = "Vec::new", skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub removed: Vec<EntryAt<E>>,
    /// Left out when empty
    #[serde(default = "Vec::new", skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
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
