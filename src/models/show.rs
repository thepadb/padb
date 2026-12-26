//! Shows placed at a Park, built on `models::placed`. See ADR 0005, ADR 0012 and ADR 0024.

use std::convert::Infallible;

use laravel::model::{create, model, update};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http::resources::show::ShowResource;

use super::placed::{
    Core, Histories, Kind, KindChanges, PlacedChanges, Placements, Save, SaveResult, placed_record,
};
use super::revision::RecordType;

#[model]
pub struct Show {
    pub id: Uuid,
    pub park_id: Uuid,
    pub area_id: Option<Uuid>,
    pub name: String,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

placed_record!(Show, show_id, ShowNameHistory, ShowStatusHistory);

pub(crate) type ShowSave = Save<(), ()>;
pub(crate) type ShowSaveResult = SaveResult<Show, Infallible>;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub(crate) struct ShowChanges {
    #[serde(flatten)]
    placed: PlacedChanges,
}

impl From<PlacedChanges> for ShowChanges {
    fn from(placed: PlacedChanges) -> Self {
        Self { placed }
    }
}

impl KindChanges for ShowChanges {
    fn placed(&self) -> &PlacedChanges {
        &self.placed
    }
}

// See ADR 0005: no Show-specific fields yet.
impl Kind for Show {
    const RECORD_TYPE: RecordType = RecordType::Show;
    const LABEL: &'static str = "Show";
    const KEY: &'static str = "show";

    type Changes = ShowChanges;
    type Before = Histories;
    type New = ();
    type Change = ();
    type Write = ();
    type Plan = ();
    type Refusal = Infallible;

    async fn write(show: Option<Self>, core: Core, _write: ()) -> laravel::Result<Self> {
        let Core {
            id,
            park_id,
            area_id,
            name,
        } = core;
        if let Some(mut show) = show {
            let version = show.version + 1;
            update!(show {
                area_id,
                name,
                version
            })
            .await?;
            Ok(show)
        } else {
            create!(Show {
                id,
                park_id,
                area_id,
                name,
            })
            .await
        }
    }

    async fn current(shows: Vec<Self>) -> laravel::Result<Vec<(Self, Histories, Value)>> {
        let Placements {
            mut histories,
            parks,
            areas,
        } = Placements::load(&shows).await?;
        shows
            .into_iter()
            .map(|show| {
                let park_name = parks.get(&show.park_id).map_or("", String::as_str);
                let area_name = show
                    .area_id
                    .and_then(|area_id| areas.get(&area_id).map(String::as_str));
                let history = histories.remove(&show.id).unwrap_or_default();
                let view = serde_json::to_value(ShowResource::from_show(
                    &show, park_name, area_name, &history,
                ))?;
                Ok((show, history, view))
            })
            .collect()
    }
}
