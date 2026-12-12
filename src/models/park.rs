//! Park, Area, Status History and Name History models. See ADR 0024.

use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::models::revision::{
    FieldChange, HistoryChange, NameHistoryEntry, ParkChanges, RecordType, Revision,
};
use crate::models::{Country, DatePrecision, User};

/// A Park's operating status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParkStatus {
    Announced,
    UnderConstruction,
    Operating,
    Refurbishing,
    Sbno,
    Closed,
    Demolished,
    Relocated,
}

#[model]
pub struct Park {
    pub id: Uuid,
    pub name: String,
    pub country: String,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Area {
    pub id: Uuid,
    pub park_id: Uuid,
    pub name: String,
}

#[model]
pub struct ParkStatusHistory {
    pub id: i64,
    pub park_id: Uuid,
    pub position: i32,
    pub status: ParkStatus,
    pub began_date: Option<Date>,
    pub began_precision: Option<DatePrecision>,
}

#[model]
pub struct ParkNameHistory {
    pub id: i64,
    pub park_id: Uuid,
    pub position: i32,
    pub name: String,
    pub first_used_date: Option<Date>,
    pub first_used_precision: Option<DatePrecision>,
}

pub enum ParkSave {
    Create {
        name: String,
        country: Country,
    },
    Rename {
        name: String,
        first_used: Option<crate::models::PartialDate>,
    },
    CorrectName {
        name: String,
        first_used: Option<crate::models::PartialDate>,
    },
    ChangeCountry(Country),
    Import {
        names: Option<Vec<NameHistoryEntry>>,
        country: Option<Country>,
    },
}

pub enum ParkSaveResult {
    Saved(Park),
    NotFound,
    Stale,
    Unchanged,
    Refused,
}

impl Park {
    // See ADR 0012, ADR 0016 and ADR 0018.
    pub async fn save_revision(
        target: Option<(Uuid, i64)>,
        contributor_id: i64,
        edit: ParkSave,
    ) -> laravel::Result<ParkSaveResult> {
        Self::save(
            target.map(|(id, version)| (id, Some(version))),
            Some(contributor_id),
            edit,
        )
        .await
    }

    pub(crate) async fn save_as_system(
        target: Option<Uuid>,
        edit: ParkSave,
    ) -> laravel::Result<ParkSaveResult> {
        Self::save(target.map(|id| (id, None)), None, edit).await
    }

    async fn save(
        target: Option<(Uuid, Option<i64>)>,
        contributor_id: Option<i64>,
        edit: ParkSave,
    ) -> laravel::Result<ParkSaveResult> {
        db::transaction(async move |_| {
            let contributor_id = if let Some(contributor_id) = contributor_id {
                let author = User::query()
                    .filter(User::id.eq(contributor_id))
                    .filter(User::email.is_not_null() & User::terms_accepted_at.is_not_null())
                    .filter(
                        User::terms_version
                            .eq(crate::http::handlers::onboarding::CURRENT_TERMS_VERSION),
                    )
                    .shared_lock()
                    .first()
                    .await?;
                if author.is_none() {
                    return Ok(ParkSaveResult::Refused);
                }
                contributor_id
            } else {
                db::query!("SELECT pg_advisory_xact_lock(hashtext('padb:system-contributor'))")
                    .statement()
                    .await?;
                if let Some(system) = User::query()
                    .filter(User::username.eq("system"))
                    .first()
                    .await?
                {
                    system.id
                } else {
                    create!(User {
                        name: "",
                        username: "system",
                        public_id: laravel::str::uuid7()
                    })
                    .await?
                    .id
                }
            };

            let (park, before, names, country) = match (target, edit) {
                (None, ParkSave::Create { name, country }) => (
                    None,
                    Vec::new(),
                    vec![NameHistoryEntry {
                        name,
                        first_used: None,
                    }],
                    country.to_string(),
                ),
                (
                    None,
                    ParkSave::Import {
                        names: Some(names),
                        country: Some(country),
                    },
                ) => (None, Vec::new(), names, country.to_string()),
                (Some((id, version)), edit) => {
                    let Some(park) = Park::query()
                        .filter(Park::id.eq(id))
                        .lock_for_update()
                        .first()
                        .await?
                    else {
                        return Ok(ParkSaveResult::NotFound);
                    };
                    if version.is_some_and(|version| park.version != version) {
                        return Ok(ParkSaveResult::Stale);
                    }
                    let before: Vec<_> = ParkNameHistory::query()
                        .filter(ParkNameHistory::park_id.eq(id))
                        .order_by(ParkNameHistory::position)
                        .get()
                        .await?
                        .into_iter()
                        .map(|entry| NameHistoryEntry {
                            name: entry.name,
                            first_used: crate::models::PartialDate::read_stored(
                                entry.first_used_date,
                                entry.first_used_precision,
                            ),
                        })
                        .collect();
                    let mut names = before.clone();
                    let mut country = park.country.clone();
                    match edit {
                        ParkSave::Rename { name, first_used } => {
                            names.push(NameHistoryEntry { name, first_used })
                        }
                        ParkSave::CorrectName { name, first_used } => {
                            if let Some(last) = names.last_mut() {
                                *last = NameHistoryEntry { name, first_used };
                            } else {
                                return Err(laravel::Error::msg("A Park must have a Name History"));
                            }
                        }
                        ParkSave::ChangeCountry(code) => country = code.to_string(),
                        ParkSave::Import {
                            names: imported,
                            country: code,
                        } => {
                            if let Some(imported) = imported {
                                names = imported;
                            }
                            if let Some(code) = code {
                                country = code.to_string();
                            }
                        }
                        ParkSave::Create { .. } => return Ok(ParkSaveResult::Refused),
                    }
                    (Some(park), before, names, country)
                }
                (None, _) => return Ok(ParkSaveResult::Refused),
            };

            let name = names
                .last()
                .ok_or_else(|| laravel::Error::msg("A Park must have a Name History"))?
                .name
                .clone();
            let changes = ParkChanges {
                name: FieldChange::between(park.as_ref().map(|park| &park.name), &name),
                country: FieldChange::between(park.as_ref().map(|park| &park.country), &country),
                name_history: HistoryChange::between(&before, &names),
            };
            if changes.is_empty() {
                return Ok(ParkSaveResult::Unchanged);
            }
            let write_history = changes.name_history.is_some();
            let id = park
                .as_ref()
                .map_or_else(laravel::str::uuid7, |park| park.id);
            create!(Revision {
                record_type: RecordType::Park,
                record_id: id,
                contributor_id,
                changes: Json(changes),
                schema_version: ParkChanges::SCHEMA_VERSION,
                accepted_at: laravel::now(),
            })
            .await?;

            let park = if let Some(mut park) = park {
                let version = park.version + 1;
                update!(park {
                    name,
                    country,
                    version
                })
                .await?;
                park
            } else {
                create!(Park { id, name, country }).await?
            };
            if write_history {
                ParkNameHistory::query()
                    .filter(ParkNameHistory::park_id.eq(id))
                    .delete()
                    .await?;
                for (position, entry) in names.into_iter().enumerate() {
                    let (first_used_date, first_used_precision) = entry
                        .first_used
                        .map(crate::models::PartialDate::to_stored)
                        .unzip();
                    create!(ParkNameHistory {
                        park_id: id,
                        position: position as i32,
                        name: entry.name,
                        first_used_date,
                        first_used_precision,
                    })
                    .await?;
                }
            }
            db::query!("INSERT INTO changes (record_type, record_id) VALUES ('park', {id})")
                .statement()
                .await?;
            Ok(ParkSaveResult::Saved(park))
        })
        .await
    }
}
