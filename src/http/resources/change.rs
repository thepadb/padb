//! The Change Feed: its entries and the one renderer per record type. See ADR 0011 and ADR 0025.

use std::collections::HashMap;

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema};
use serde::Serialize;
use serde_json::Value;

use super::district::{DistrictDetailResource, find_district};
use super::event::{EventResource, current_event};
use super::hotel::{HotelDetailResource, find_hotel};
use super::manufacturer::{ManufacturerResource, current_manufacturer};
use super::meet_and_greet::{MeetAndGreetResource, current_meet_and_greet};
use super::operator::{OperatorResource, current_operator};
use super::park::{ParkResource, find_park, load_park_resources};
use super::resort::{ResortDetailResource, find_resort};
use super::restaurant::{RestaurantResource, current_restaurant};
use super::revision::{record_removed_at, revision_time};
use super::ride::{RideResource, current_ride};
use super::ride_model::{RideModelResource, current_ride_model};
use super::shop::{ShopResource, current_shop};
use super::show::{ShowResource, current_show};
use super::walk_through::{WalkThroughResource, current_walk_through};
use crate::models::{Park, RecordType};

/// A record's current public state, as its API detail response returns it.
#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
pub enum ChangeRecord {
    Park(Box<ParkResource>),
    Resort(Box<ResortDetailResource>),
    Hotel(Box<HotelDetailResource>),
    District(Box<DistrictDetailResource>),
    Manufacturer(Box<ManufacturerResource>),
    Ride(Box<RideResource>),
    RideModel(Box<RideModelResource>),
    Operator(Box<OperatorResource>),
    Show(Box<ShowResource>),
    MeetAndGreet(Box<MeetAndGreetResource>),
    WalkThrough(Box<WalkThroughResource>),
    Restaurant(Box<RestaurantResource>),
    Shop(Box<ShopResource>),
    Event(Box<EventResource>),
}

impl ChangeRecord {
    pub(crate) fn schema(record_type: RecordType) -> Schema {
        let generator = SchemaSettings::default().for_serialize().into_generator();
        match record_type {
            RecordType::Park => generator.into_root_schema_for::<ParkResource>(),
            RecordType::Resort => generator.into_root_schema_for::<ResortDetailResource>(),
            RecordType::Hotel => generator.into_root_schema_for::<HotelDetailResource>(),
            RecordType::District => generator.into_root_schema_for::<DistrictDetailResource>(),
            RecordType::Manufacturer => generator.into_root_schema_for::<ManufacturerResource>(),
            RecordType::Ride => generator.into_root_schema_for::<RideResource>(),
            RecordType::RideModel => generator.into_root_schema_for::<RideModelResource>(),
            RecordType::Operator => generator.into_root_schema_for::<OperatorResource>(),
            RecordType::Show => generator.into_root_schema_for::<ShowResource>(),
            RecordType::MeetAndGreet => generator.into_root_schema_for::<MeetAndGreetResource>(),
            RecordType::WalkThrough => generator.into_root_schema_for::<WalkThroughResource>(),
            RecordType::Restaurant => generator.into_root_schema_for::<RestaurantResource>(),
            RecordType::Shop => generator.into_root_schema_for::<ShopResource>(),
            RecordType::Event => generator.into_root_schema_for::<EventResource>(),
        }
    }

    async fn load(record_type: RecordType, id: Uuid) -> laravel::Result<Option<Value>> {
        macro_rules! render {
            ($variant:ident, $record:expr) => {
                $record.map(|record| Self::$variant(Box::new(record)))
            };
        }
        let record = match record_type {
            RecordType::Park => render!(Park, find_park(id).await?),
            RecordType::Resort => render!(Resort, find_resort(id).await?),
            RecordType::Hotel => render!(Hotel, find_hotel(id).await?),
            RecordType::District => render!(District, find_district(id).await?),
            RecordType::Manufacturer => render!(
                Manufacturer,
                current_manufacturer(id).await?.map(|(record, _)| record)
            ),
            RecordType::Ride => render!(Ride, current_ride(id).await?.map(|(record, _)| record)),
            RecordType::RideModel => render!(
                RideModel,
                current_ride_model(id).await?.map(|(record, _)| record)
            ),
            RecordType::Operator => render!(
                Operator,
                current_operator(id).await?.map(|(record, _)| record)
            ),
            RecordType::Show => render!(Show, current_show(id).await?.map(|(record, _)| record)),
            RecordType::MeetAndGreet => render!(
                MeetAndGreet,
                current_meet_and_greet(id).await?.map(|(record, _)| record)
            ),
            RecordType::WalkThrough => render!(
                WalkThrough,
                current_walk_through(id).await?.map(|(record, _)| record)
            ),
            RecordType::Restaurant => render!(
                Restaurant,
                current_restaurant(id).await?.map(|(record, _)| record)
            ),
            RecordType::Shop => render!(Shop, current_shop(id).await?.map(|(record, _)| record)),
            RecordType::Event => render!(Event, current_event(id).await?.map(|(record, _)| record)),
        };
        Ok(record.map(serde_json::to_value).transpose()?)
    }

    /// Loads every live public record of `record_type` in ID order using the API detail view struct.
    pub async fn load_all(record_type: RecordType) -> laravel::Result<Vec<Value>> {
        if record_type == RecordType::Park {
            let parks = Park::query().order_by(Park::id).get().await?;
            return load_park_resources(parks)
                .await?
                .into_iter()
                .map(|park| Ok(serde_json::to_value(Self::Park(Box::new(park)))?))
                .collect();
        }
        let ids: Vec<Uuid> = db::table(record_type.dump_file_stem())
            .order_by(db::col("id"))
            .pluck("id")
            .await?;
        let mut rendered = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(value) = Box::pin(Self::load(record_type, id)).await? {
                rendered.push(value);
            }
        }
        Ok(rendered)
    }
}

/// One change to a public record.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ChangeResource {
    /// Pass as `after` to read the entries that follow this one.
    pub cursor: String,
    /// What kind of record changed.
    pub record_type: RecordType,
    /// UUIDv7 identifier of the record.
    pub record_id: String,
    /// RFC 3339 timestamp of the change.
    pub changed_at: String,
    /// The record's current public state, absent when it has been removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<ChangeRecord>")]
    pub record: Option<Value>,
    /// RFC 3339 timestamp when the record was removed, present instead of `record`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed_at: Option<String>,
}

/// One page of the Change Feed from `/api/v1/changes`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ChangePageResource {
    /// Entries in feed order.
    pub changes: Vec<ChangeResource>,
    /// Cursor to pass as `after` to read on; null only when no cursor was given and there are no entries.
    pub next: Option<String>,
}

/// A position in the feed: a change row's transaction ID, then its row ID. The default precedes every row.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChangeCursor {
    transaction_id: u64,
    id: i64,
}

impl ChangeCursor {
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.len() != 32
            || !raw
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        {
            return None;
        }
        let (transaction_id, id) = raw.split_at(16);
        Some(Self {
            transaction_id: u64::from_str_radix(transaction_id, 16).ok()?,
            id: i64::from_str_radix(id, 16).ok()?,
        })
    }

    fn encode(self) -> String {
        format!("{:016x}{:016x}", self.transaction_id, self.id)
    }
}

#[derive(db::FromRow)]
struct ChangeRow {
    id: i64,
    record_type: RecordType,
    record_id: Uuid,
    // `xid8` is read as text.
    position: String,
    changed_at: Timestamp,
}

#[derive(db::FromRow)]
struct SafeCursorRow {
    id: i64,
    // `xid8` is read as text.
    position: String,
}

/// Returns the latest Change Feed cursor whose transaction committed before the current snapshot's `xmin`.
pub async fn safe_cursor() -> laravel::Result<Option<String>> {
    // See ADR 0011 and ADR 0024.
    let row: Option<SafeCursorRow> = db::query!(
        "SELECT id, transaction_id::text AS position
         FROM changes
         WHERE transaction_id < pg_snapshot_xmin(pg_current_snapshot())
         ORDER BY transaction_id DESC, id DESC
         LIMIT 1"
    )
    .select_as()
    .await?
    .into_iter()
    .next();
    let Some(row) = row else {
        return Ok(None);
    };
    let transaction_id = row
        .position
        .parse()
        .map_err(|_| laravel::Error::msg("A change has no transaction ID"))?;
    Ok(Some(
        ChangeCursor {
            transaction_id,
            id: row.id,
        }
        .encode(),
    ))
}

/// Lists up to `limit` entries after `after`, holding back any that an open transaction could still precede.
pub async fn list_changes(
    after: Option<ChangeCursor>,
    limit: u64,
) -> laravel::Result<ChangePageResource> {
    let mut next = after.map(ChangeCursor::encode);
    let cursor = after.unwrap_or_default();
    let transaction_id = cursor.transaction_id.to_string();
    let id = cursor.id;
    let limit = limit as i64;
    // See ADR 0011 and ADR 0024.
    let rows: Vec<ChangeRow> = db::query!(
        "SELECT id, record_type, record_id, transaction_id::text AS position, changed_at
         FROM changes
         WHERE transaction_id < pg_snapshot_xmin(pg_current_snapshot())
             AND (transaction_id, id) > ({transaction_id}::text::xid8, {id})
         ORDER BY transaction_id, id
         LIMIT {limit}"
    )
    .select_as()
    .await?;

    let park_ids: Vec<Uuid> = rows
        .iter()
        .filter(|row| row.record_type == RecordType::Park)
        .map(|row| row.record_id)
        .collect();
    let mut records = HashMap::new();
    if !park_ids.is_empty() {
        let parks = Park::query().filter(Park::id.is_in(park_ids)).get().await?;
        for park in load_park_resources(parks).await? {
            // One removed while loading has no history left; it is read again below.
            if !park.name_history.is_empty() {
                let id = park.id.clone();
                let record = serde_json::to_value(ChangeRecord::Park(Box::new(park)))?;
                records.insert(id, Some(record));
            }
        }
    }

    let mut changes = Vec::with_capacity(rows.len());
    for row in rows {
        let record_id = row.record_id.to_string();
        let record = match records.get(&record_id) {
            Some(record) => record.clone(),
            None => {
                let record = ChangeRecord::load(row.record_type, row.record_id).await?;
                records.insert(record_id.clone(), record.clone());
                record
            }
        };
        let changed_at = revision_time(row.changed_at);
        let removed_at = if record.is_none() {
            let removed_at = record_removed_at(row.record_type, row.record_id).await?;
            Some(removed_at.unwrap_or_else(|| changed_at.clone()))
        } else {
            None
        };
        let cursor = ChangeCursor {
            transaction_id: row
                .position
                .parse()
                .map_err(|_| laravel::Error::msg("A change has no transaction ID"))?,
            id: row.id,
        }
        .encode();
        next = Some(cursor.clone());
        changes.push(ChangeResource {
            cursor,
            record_type: row.record_type,
            record_id,
            changed_at,
            record,
            removed_at,
        });
    }
    Ok(ChangePageResource { changes, next })
}
