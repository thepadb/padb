//! Areas: the named parts of a Park, saved by ID with it. See ADR 0012

use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::ApiError;
use crate::parks::ParkId;
use crate::revision::FieldChange;

/// An Area's ID. See ADR 0008
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct AreaId(Uuid);

impl fmt::Display for AreaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// An Area's Original Name, never blank.
///
/// Checked when read from a request; read from the database unchecked, where `area_name_not_blank` holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(try_from = "String")]
#[sqlx(transparent)]
pub struct AreaName(String);

impl TryFrom<String> for AreaName {
    type Error = String;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        // Saved as entered, not trimmed: a Revision holds what the Contributor entered
        if name.trim().is_empty() {
            return Err("An Area needs a name".to_owned());
        }
        Ok(Self(name))
    }
}

/// A named part of one Park.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Area {
    /// UUIDv7. See ADR 0008
    #[schema(value_type = Uuid)]
    pub id: AreaId,
    /// Original Name
    #[schema(value_type = String, example = "Fantasyland")]
    pub name: AreaName,
}

/// An Area as a save sends it: with the ID of one of the Park's Areas to update it, or without to add it.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AreaSave {
    /// One of the Park's Areas, to update it; left out to add a new one
    #[serde(default)]
    #[schema(value_type = Option<Uuid>)]
    pub id: Option<AreaId>,
    #[schema(value_type = String, example = "Forbidden Valley")]
    pub name: AreaName,
}

/// How a save changed a Park's Areas, by ID. See ADR 0012
#[derive(Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct AreasChange {
    /// Left out when empty
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub added: Vec<Area>,
    /// Left out when empty
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub removed: Vec<Area>,
    /// Left out when empty
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub changed: Vec<AreaChange>,
}

/// An Area a save changed, with only its fields that changed.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct AreaChange {
    #[schema(value_type = Uuid)]
    pub id: AreaId,
    /// Left out when unchanged
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<FieldChange<Option<String>>>)]
    pub name: Option<FieldChange<AreaName>>,
}

impl AreasChange {
    fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }

    /// The change that undoes this one: Areas it added removed, those it removed added back with their IDs, and names it
    /// changed changed back. See ADR 0012
    pub fn reversed(&self) -> Self {
        Self {
            added: self.removed.clone(),
            removed: self.added.clone(),
            changed: self
                .changed
                .iter()
                .map(|change| AreaChange {
                    id: change.id,
                    name: change.name.as_ref().map(FieldChange::reversed),
                })
                .collect(),
        }
    }

    /// Whether this change still fits `current`, a Park's Areas: every Area it removes or changes is there as it was, and
    /// none it adds is. `current` may still differ from the Areas it was worked out against, in Areas it left alone.
    pub fn fits(&self, current: &[Area]) -> bool {
        let find = |id| current.iter().find(|area| area.id == id);
        self.removed
            .iter()
            .all(|removed| find(removed.id) == Some(removed))
            && self.changed.iter().all(|changed| {
                find(changed.id).is_some_and(|area| {
                    changed
                        .name
                        .as_ref()
                        .is_none_or(|name| name.from.as_ref() == Some(&area.name))
                })
            })
            && self.added.iter().all(|added| find(added.id).is_none())
    }
}

/// The Areas of the Parks `ids`, each by name; Parks with none are left out.
pub async fn load_areas(
    db: impl PgExecutor<'_>,
    ids: &[ParkId],
) -> Result<HashMap<ParkId, Vec<Area>>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT park_id AS "park_id: ParkId", id AS "id: AreaId", name AS "name: AreaName"
         FROM area WHERE park_id = ANY($1)
         ORDER BY park_id, name, id"#,
        ids as _,
    )
    .fetch_all(db)
    .await?;
    let mut areas: HashMap<ParkId, Vec<Area>> = HashMap::new();
    for row in rows {
        areas.entry(row.park_id).or_default().push(Area {
            id: row.id,
            name: row.name,
        });
    }
    Ok(areas)
}

impl AreasChange {
    /// How `wanted`, the Areas a save sends, changes `current`, the Park's Areas, or none if it does not; new Areas get their IDs here, before anything is written. See ADR 0008 and ADR 0012
    ///
    /// Refuses IDs that are not among `current`, or are sent twice.
    pub fn between(current: &[Area], wanted: Vec<AreaSave>) -> Result<Option<Self>, ApiError> {
        let current_by_id: HashMap<AreaId, &Area> =
            current.iter().map(|area| (area.id, area)).collect();
        let mut sent_ids = HashSet::new();
        for id in wanted.iter().filter_map(|area| area.id) {
            // Also refuses Areas of other Parks, whose IDs are never among this Park's
            if !current_by_id.contains_key(&id) {
                return Err(ApiError::Invalid(format!(
                    "Area {id} is not one of this Park's Areas"
                )));
            }
            if !sent_ids.insert(id) {
                return Err(ApiError::Invalid(format!(
                    "Area {id} is sent more than once"
                )));
            }
        }

        let mut change = Self {
            removed: current
                .iter()
                .filter(|area| !sent_ids.contains(&area.id))
                .cloned()
                .collect(),
            ..Self::default()
        };
        for area in wanted {
            match area.id {
                Some(id) => {
                    if let Some(name) =
                        FieldChange::between(current_by_id[&id].name.clone(), area.name)
                    {
                        change.changed.push(AreaChange {
                            id,
                            name: Some(name),
                        });
                    }
                }
                None => change.added.push(Area {
                    id: AreaId(Uuid::now_v7()),
                    name: area.name,
                }),
            }
        }
        Ok((!change.is_empty()).then_some(change))
    }

    /// Writes this change to the Park `park`'s Areas, inside the save's transaction. See ADR 0012
    pub async fn apply(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        park: ParkId,
    ) -> Result<(), sqlx::Error> {
        let removed_ids: Vec<AreaId> = self.removed.iter().map(|area| area.id).collect();
        sqlx::query!("DELETE FROM area WHERE id = ANY($1)", &removed_ids as _)
            .execute(&mut **tx)
            .await?;
        for area in &self.changed {
            if let Some(FieldChange { to: Some(name), .. }) = &area.name {
                sqlx::query!(
                    "UPDATE area SET name = $2 WHERE id = $1",
                    area.id as _,
                    name as _,
                )
                .execute(&mut **tx)
                .await?;
            }
        }
        for area in &self.added {
            sqlx::query!(
                "INSERT INTO area (id, park_id, name) VALUES ($1, $2, $3)",
                area.id as _,
                park as _,
                &area.name as _,
            )
            .execute(&mut **tx)
            .await?;
        }
        Ok(())
    }
}
