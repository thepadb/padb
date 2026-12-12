//! Park, Area, Status History and Name History models. See ADR 0024.

use laravel::model::model;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::models::DatePrecision;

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
