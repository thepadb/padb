//! Name History: every name something has had, in order, the last being its current name. See ADR 0010 and ADR 0018

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::park_name::ParkName;
use crate::partial_date::PartialDate;

/// One name in a Name History, with the Partial Date it was first used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
// A misspelt `first_used` would otherwise be dropped and the name saved as undated
#[serde(deny_unknown_fields)]
pub struct NameHistoryEntry {
    #[schema(value_type = String, example = "Alton Park")]
    pub name: ParkName,
    /// When the name was first used, as reduced-precision ISO 8601 (`2022`, `2022-11` or `2022-11-06`); null when unknown. See ADR 0010
    #[serde(default)]
    #[schema(value_type = Option<String>, required, example = "1924")]
    pub first_used: Option<PartialDate>,
}

/// A Name History as a save sends it: never empty, so its last entry is always the current name. See ADR 0018
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(try_from = "Vec<NameHistoryEntry>")]
#[schema(value_type = Vec<NameHistoryEntry>, min_items = 1)]
pub struct NameHistory(Vec<NameHistoryEntry>);

impl TryFrom<Vec<NameHistoryEntry>> for NameHistory {
    type Error = String;

    fn try_from(entries: Vec<NameHistoryEntry>) -> Result<Self, Self::Error> {
        if entries.is_empty() {
            return Err(
                "A Park needs at least one name, the last being its current name".to_owned(),
            );
        }
        Ok(Self(entries))
    }
}

impl NameHistory {
    /// The current name, which is the last entry's, and every entry in order.
    pub fn into_parts(self) -> (ParkName, Vec<NameHistoryEntry>) {
        let current = self
            .0
            .last()
            .expect("never empty, checked when read")
            .name
            .clone();
        (current, self.0)
    }
}
