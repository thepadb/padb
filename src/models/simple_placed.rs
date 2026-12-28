//! Park-placed kinds with no fields of their own. See ADR 0005 and ADR 0012.

macro_rules! simple_placed {
    ($Record:ident, $Names:ident, $Statuses:ident, $owner:ident,
     $SaveType:ident, $SaveResultType:ident, $Changes:ident,
     $resource_module:ident, $Resource:ident, $from_record:ident, $label:literal, $key:literal) => {
        use std::convert::Infallible;

        use laravel::model::{create, model, update};
        use laravel::str::Uuid;
        use laravel::time::Timestamp;
        use serde::{Deserialize, Serialize};
        use serde_json::Value;

        use crate::http::resources::placed::seasonal_occurrences;
        use crate::http::resources::$resource_module::$Resource;

        use super::placed::{
            Core, Histories, Kind, KindChanges, PlacedChanges, Placements, Save, SaveResult,
            placed_record,
        };
        use super::revision::RecordType;

        #[model]
        pub struct $Record {
            pub id: Uuid,
            pub park_id: Uuid,
            pub area_id: Option<Uuid>,
            pub name: String,
            #[default]
            pub version: i64,
            pub created_at: Timestamp,
            pub updated_at: Timestamp,
        }

        placed_record!($Record, $owner, $Names, $Statuses);

        pub(crate) type $SaveType = Save<(), ()>;
        pub(crate) type $SaveResultType = SaveResult<$Record, Infallible>;

        #[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
        pub(crate) struct $Changes {
            #[serde(flatten)]
            placed: PlacedChanges,
        }

        impl From<PlacedChanges> for $Changes {
            fn from(placed: PlacedChanges) -> Self {
                Self { placed }
            }
        }

        impl KindChanges for $Changes {
            fn placed(&self) -> &PlacedChanges {
                &self.placed
            }
        }

        // See ADR 0005.
        impl Kind for $Record {
            const RECORD_TYPE: RecordType = RecordType::$Record;
            const LABEL: &'static str = $label;
            const KEY: &'static str = $key;

            type Changes = $Changes;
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
                    create!($Record {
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
                    memberships,
                } = Placements::load(&shows).await?;
                shows
                    .into_iter()
                    .map(|show| {
                        let park_name = parks.get(&show.park_id).map_or("", String::as_str);
                        let area_name = show
                            .area_id
                            .and_then(|area_id| areas.get(&area_id).map(String::as_str));
                        let history = histories.remove(&show.id).unwrap_or_default();
                        let view = serde_json::to_value($Resource::$from_record(
                            &show,
                            park_name,
                            area_name,
                            &history,
                            seasonal_occurrences(memberships.get(&show.id)),
                        ))?;
                        Ok((show, history, view))
                    })
                    .collect()
            }
        }
    };
}

pub(super) use simple_placed;
