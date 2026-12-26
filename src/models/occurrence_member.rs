//! What ran in an Occurrence: anything placed at a Park. See ADR 0012.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, col};
use laravel::model::{create, model};
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::validation::{InvalidInput, invalid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Event, Occurrence, RecordType};

/// The kinds placed at a Park.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    Enum,
    JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum MemberKind {
    Ride,
    Show,
    MeetAndGreet,
    WalkThrough,
    Restaurant,
    Shop,
}

impl MemberKind {
    pub const ALL: [Self; 6] = [
        Self::Ride,
        Self::Show,
        Self::MeetAndGreet,
        Self::WalkThrough,
        Self::Restaurant,
        Self::Shop,
    ];

    pub fn record_type(self) -> RecordType {
        match self {
            Self::Ride => RecordType::Ride,
            Self::Show => RecordType::Show,
            Self::MeetAndGreet => RecordType::MeetAndGreet,
            Self::WalkThrough => RecordType::WalkThrough,
            Self::Restaurant => RecordType::Restaurant,
            Self::Shop => RecordType::Shop,
        }
    }

    pub(crate) fn table(self) -> &'static str {
        match self {
            Self::Ride => "rides",
            Self::Show => "shows",
            Self::MeetAndGreet => "meet_and_greets",
            Self::WalkThrough => "walk_throughs",
            Self::Restaurant => "restaurants",
            Self::Shop => "shops",
        }
    }
}

/// A member as sent to be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemberRef {
    pub kind: MemberKind,
    pub id: Uuid,
}

/// A member as an Occurrence lists it and as a Revision recorded it.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OccurrenceMemberEntry {
    pub kind: MemberKind,
    pub id: Uuid,
    pub name: String,
}

// A member's rename leaves the entry the same, so earlier diffs still fit
impl PartialEq for OccurrenceMemberEntry {
    fn eq(&self, other: &Self) -> bool {
        (self.kind, self.id) == (other.kind, other.id)
    }
}

impl Eq for OccurrenceMemberEntry {}

#[model]
pub struct OccurrenceMember {
    pub id: i64,
    pub occurrence_id: Uuid,
    pub ride_id: Option<Uuid>,
    pub show_id: Option<Uuid>,
    pub meet_and_greet_id: Option<Uuid>,
    pub walk_through_id: Option<Uuid>,
    pub restaurant_id: Option<Uuid>,
    pub shop_id: Option<Uuid>,
}

impl OccurrenceMember {
    fn member(&self) -> Option<MemberRef> {
        [
            (MemberKind::Ride, self.ride_id),
            (MemberKind::Show, self.show_id),
            (MemberKind::MeetAndGreet, self.meet_and_greet_id),
            (MemberKind::WalkThrough, self.walk_through_id),
            (MemberKind::Restaurant, self.restaurant_id),
            (MemberKind::Shop, self.shop_id),
        ]
        .into_iter()
        .find_map(|(kind, id)| id.map(|id| MemberRef { kind, id }))
    }

    fn column(kind: MemberKind) -> &'static str {
        match kind {
            MemberKind::Ride => "ride_id",
            MemberKind::Show => "show_id",
            MemberKind::MeetAndGreet => "meet_and_greet_id",
            MemberKind::WalkThrough => "walk_through_id",
            MemberKind::Restaurant => "restaurant_id",
            MemberKind::Shop => "shop_id",
        }
    }
}

/// Each Occurrence's members, by kind then ID, with their current names.
pub(crate) async fn load_members(
    occurrences: Vec<Uuid>,
) -> laravel::Result<HashMap<Uuid, Vec<OccurrenceMemberEntry>>> {
    let mut members = HashMap::<_, Vec<_>>::new();
    if occurrences.is_empty() {
        return Ok(members);
    }
    let mut rows: Vec<_> = OccurrenceMember::query()
        .filter(OccurrenceMember::occurrence_id.is_in(occurrences))
        .get()
        .await?
        .into_iter()
        .filter_map(|row| row.member().map(|member| (row.occurrence_id, member)))
        .collect();
    rows.sort_by_key(|(_, member)| *member);
    let names = RecordType::current_names(
        rows.iter()
            .map(|(_, member)| (member.kind.record_type(), member.id)),
    )
    .await?;
    for (occurrence, member) in rows {
        members
            .entry(occurrence)
            .or_default()
            .push(OccurrenceMemberEntry {
                kind: member.kind,
                id: member.id,
                name: names
                    .get(&(member.kind.record_type(), member.id))
                    .cloned()
                    .unwrap_or_default(),
            });
    }
    Ok(members)
}

/// Each wanted member as an entry, or why it can't be one of an Occurrence of an Event at `park`. Holds the members
/// until the transaction ends, so none is removed meanwhile.
pub(crate) async fn check_members(
    park: Uuid,
    mut wanted: Vec<MemberRef>,
) -> laravel::Result<Result<Vec<OccurrenceMemberEntry>, String>> {
    wanted.sort();
    let mut found = HashMap::new();
    for kind in MemberKind::ALL {
        let ids: Vec<Uuid> = wanted
            .iter()
            .filter(|member| member.kind == kind)
            .map(|member| member.id)
            .collect();
        if ids.is_empty() {
            continue;
        }
        let rows: Vec<(Uuid, String, Option<Uuid>)> = db::table(kind.table())
            .select(["id", "name", "park_id"])
            .filter(col("id").is_in(ids))
            .order_by("id")
            .shared_lock()
            .get()
            .await?;
        for (id, name, park_id) in rows {
            found.insert(MemberRef { kind, id }, (name, park_id));
        }
    }
    let mut seen = HashSet::new();
    let mut entries = Vec::with_capacity(wanted.len());
    for member in wanted {
        let label = member.kind.record_type().label();
        let Some((name, park_id)) = found.get(&member) else {
            return Ok(Err(format!(
                "{label} {} isn’t a current {label}: it may be awaiting review, removed or unknown.",
                member.id
            )));
        };
        if park_id.is_none() {
            return Ok(Err(format!("{label} “{name}” is not at a Park.")));
        }
        if *park_id != Some(park) {
            return Ok(Err(format!("{label} “{name}” is at another Park.")));
        }
        if !seen.insert(member) {
            return Ok(Err(format!("{label} “{name}” is listed more than once.")));
        }
        entries.push(OccurrenceMemberEntry {
            kind: member.kind,
            id: member.id,
            name: name.clone(),
        });
    }
    Ok(Ok(entries))
}

/// Replaces the members of each Occurrence given.
pub(crate) async fn write_members(
    occurrences: Vec<(Uuid, Vec<OccurrenceMemberEntry>)>,
) -> laravel::Result<()> {
    if occurrences.is_empty() {
        return Ok(());
    }
    OccurrenceMember::query()
        .filter(
            OccurrenceMember::occurrence_id
                .is_in(occurrences.iter().map(|(id, _)| *id).collect::<Vec<_>>()),
        )
        .delete()
        .await?;
    for (occurrence_id, members) in occurrences {
        for member in members {
            let of = |kind| (member.kind == kind).then_some(member.id);
            create!(OccurrenceMember {
                occurrence_id,
                ride_id: of(MemberKind::Ride),
                show_id: of(MemberKind::Show),
                meet_and_greet_id: of(MemberKind::MeetAndGreet),
                walk_through_id: of(MemberKind::WalkThrough),
                restaurant_id: of(MemberKind::Restaurant),
                shop_id: of(MemberKind::Shop),
            })
            .await?;
        }
    }
    Ok(())
}

/// The Occurrences listing each of these records as a member, with their Events, by start.
pub(crate) async fn memberships(
    kind: MemberKind,
    ids: Vec<Uuid>,
) -> laravel::Result<HashMap<Uuid, Vec<(Event, Occurrence)>>> {
    let mut memberships = HashMap::<_, Vec<_>>::new();
    if ids.is_empty() {
        return Ok(memberships);
    }
    let rows: Vec<(Uuid, Uuid)> = db::table("occurrence_members")
        .select([OccurrenceMember::column(kind), "occurrence_id"])
        .filter(col(OccurrenceMember::column(kind)).is_in(ids))
        .get()
        .await?;
    if rows.is_empty() {
        return Ok(memberships);
    }
    let occurrences: Vec<Occurrence> = Occurrence::query()
        .filter(Occurrence::id.is_in(rows.iter().map(|(_, id)| *id).collect::<Vec<_>>()))
        .order_by(Occurrence::start_date)
        .order_by(Occurrence::id)
        .get()
        .await?;
    let events: HashMap<Uuid, Event> = Event::query()
        .find_many(
            occurrences
                .iter()
                .map(|occurrence| occurrence.event_id)
                .collect::<Vec<_>>(),
        )
        .await?
        .into_iter()
        .map(|event| (event.id, event))
        .collect();
    for occurrence in occurrences {
        let Some(event) = events.get(&occurrence.event_id) else {
            continue;
        };
        for (record, id) in &rows {
            if *id == occurrence.id {
                memberships
                    .entry(*record)
                    .or_default()
                    .push((event.clone(), occurrence.clone()));
            }
        }
    }
    Ok(memberships)
}

/// Refuses removing a record that Occurrences still list, naming their Events.
pub(crate) async fn check_not_member(kind: MemberKind, id: Uuid) -> laravel::Result<()> {
    if let Some(names) = listing_event_names(kind, id).await? {
        let label = kind.record_type().label();
        invalid!(revision => format!(
            "Occurrences of these Events still list this {label}: {names}. Remove it from them before removing it.",
        ));
    }
    Ok(())
}

pub(crate) async fn check_owner_change(
    kind: MemberKind,
    id: Uuid,
    field: &str,
) -> laravel::Result<()> {
    if let Some(names) = listing_event_names(kind, id).await? {
        let label = kind.record_type().label();
        return Err(InvalidInput::new().with(field, format!(
            "Occurrences of these Events still list this {label}: {names}. Remove it from them before changing its owner.",
        )).into());
    }
    Ok(())
}

async fn listing_event_names(kind: MemberKind, id: Uuid) -> laravel::Result<Option<String>> {
    Ok(memberships(kind, vec![id])
        .await?
        .remove(&id)
        .map(|listed| {
            let mut names: Vec<_> = listed.into_iter().map(|(event, _)| event.name).collect();
            names.sort();
            names.dedup();
            names.join(", ")
        }))
}
