//! Public view structs and read queries for Operators. See ADR 0025.

use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::resources::NameHistoryEntryResource;
use crate::models::operator::load_names;
use crate::models::{
    NameHistoryEntry, Operator, Park, ParkDetails, ParkOperatorHistory, PartialDate,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OperatorRefResource {
    pub id: String,
    pub name: String,
}

impl From<Operator> for OperatorRefResource {
    fn from(operator: Operator) -> Self {
        Self {
            id: operator.id.to_string(),
            name: operator.name,
        }
    }
}

/// An Operator as exposed by the public API and Inertia pages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OperatorResource {
    /// UUIDv7 identifier.
    pub id: String,
    /// Current name.
    pub name: String,
    /// Country code: ISO 3166-1 alpha-2, or ISO 3166-2 for the countries of the UK (`GB-ENG`, `GB-NIR`, `GB-SCT`, `GB-WLS`), or null if unknown.
    pub country: Option<String>,
    /// Name History in saved order; the last entry is the current name.
    pub name_history: Vec<NameHistoryEntryResource>,
}

/// One page of Operators from `/api/v1/operators`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OperatorPageResource {
    /// Operators on this page, oldest first.
    pub operators: Vec<OperatorResource>,
    /// Cursor to pass as `after` for the next page, or null when the list ends.
    pub next: Option<String>,
}

impl OperatorResource {
    pub(crate) fn from_operator(operator: &Operator, names: &[NameHistoryEntry]) -> Self {
        Self {
            id: operator.id.to_string(),
            name: operator.name.clone(),
            country: operator.country.clone(),
            name_history: names
                .iter()
                .map(|entry| NameHistoryEntryResource {
                    name: entry.name.clone(),
                    first_used: entry.first_used,
                })
                .collect(),
        }
    }
}

pub async fn current_operator(id: Uuid) -> laravel::Result<Option<(OperatorResource, i64)>> {
    let Some(operator) = Operator::find(id).await? else {
        return Ok(None);
    };
    let mut names = load_names(vec![id]).await?;
    let Some(names) = names.remove(&id) else {
        return Ok(None);
    };
    Ok(Some((
        OperatorResource::from_operator(&operator, &names),
        operator.version,
    )))
}

pub async fn list_operators(
    after: Option<Uuid>,
    limit: u64,
) -> laravel::Result<OperatorPageResource> {
    let mut query = Operator::query().order_by(Operator::id);
    if let Some(after) = after {
        query = query.filter(Operator::id.gt(after));
    }
    let mut rows = query.limit(limit + 1).get().await?;
    let has_more = rows.len() as u64 > limit;
    rows.truncate(limit as usize);
    let next = if has_more {
        rows.last().map(|record| record.id.to_string())
    } else {
        None
    };
    let names = load_names(rows.iter().map(|record| record.id).collect()).await?;
    let operators = rows
        .iter()
        .map(|record| {
            OperatorResource::from_operator(
                record,
                names.get(&record.id).map_or(&[], Vec::as_slice),
            )
        })
        .collect();
    Ok(OperatorPageResource { operators, next })
}

/// A time an Operator ran a Park, on the Operator's sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OperatorParkResource {
    pub id: String,
    pub name: String,
    /// Whether the Operator is the Park's current one.
    pub current: bool,
    /// When the Operator took over, or null if unknown.
    pub from: Option<PartialDate>,
    /// When the next Operator took over, or null if current or unknown.
    pub until: Option<PartialDate>,
}

/// The Parks naming the Operator in their Operator History: current ones first, then by name.
pub async fn list_operator_parks(id: Uuid) -> laravel::Result<Vec<OperatorParkResource>> {
    let park_ids: Vec<Uuid> = ParkOperatorHistory::query()
        .filter(ParkOperatorHistory::operator_id.eq(id))
        .get()
        .await?
        .into_iter()
        .map(|entry| entry.park_id)
        .collect();
    if park_ids.is_empty() {
        return Ok(Vec::new());
    }
    let parks = Park::query()
        .filter(Park::id.is_in(park_ids))
        .order_by(Park::name)
        .order_by(Park::id)
        .get()
        .await?;
    let details = ParkDetails::load(parks.iter().map(|park| park.id).collect()).await?;
    let mut listed: Vec<_> = parks
        .iter()
        .flat_map(|park| {
            let history = details
                .get(&park.id)
                .map_or(&[][..], |details| &details.operators);
            history
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.operator.id == id)
                .map(|(position, entry)| {
                    let next = history.get(position + 1);
                    OperatorParkResource {
                        id: park.id.to_string(),
                        name: park.name.clone(),
                        current: next.is_none(),
                        from: entry.took_over,
                        until: next.and_then(|next| next.took_over),
                    }
                })
        })
        .collect();
    listed.sort_by_key(|park| !park.current);
    Ok(listed)
}
