// PROTOTYPE: public API Park, shaped as an API Resource.
use laravel::prelude::*;
use laravel_openapi::schemars::JsonSchema;
use serde::Serialize;

use crate::models::Park;

/// A Park, as the public API shows it.
#[derive(Serialize, JsonSchema)]
#[schemars(crate = "laravel_openapi::schemars")]
pub struct ParkResource {
    /// UUIDv7. See ADR 0008.
    pub id: String,
    /// The Original Name.
    pub name: String,
    /// ISO 3166-1 alpha-2.
    pub country: String,
}

pub async fn show(park: Park) -> Json<ParkResource> {
    Json(ParkResource { id: park.id.to_string(), name: park.name, country: park.country })
}
