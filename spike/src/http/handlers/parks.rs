// PROTOTYPE
use laravel::head::{self, Head};
use laravel::inertia::Page;
use schemars::JsonSchema;
use serde::Serialize;

use crate::models::{DatePrecision, Park, ParkName};

#[derive(Serialize, JsonSchema)]
pub struct ParkView {
    pub id: String,
    pub name: String,
    pub country: String,
}

#[derive(Serialize, JsonSchema)]
pub struct ParkNameView {
    pub position: i32,
    pub name: String,
    pub first_used_precision: Option<DatePrecision>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Parks/Show")]
pub struct ShowProps {
    pub park: ParkView,
    pub names: Vec<ParkNameView>,
}

pub async fn show(park: Park) -> laravel::Result<Page> {
    head::merge(Head::new().title(&park.name));
    let names = ParkName::query().filter(ParkName::park_id.eq(park.id)).order_by(ParkName::position).get().await?;
    Ok(typegen::render(ShowProps {
        park: ParkView { id: park.id.to_string(), name: park.name, country: park.country },
        names: names
            .into_iter()
            .map(|n| ParkNameView { position: n.position, name: n.name, first_used_precision: n.first_used_precision })
            .collect(),
    }))
}
