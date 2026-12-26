//! Park-placed kinds with no fields of their own. See ADR 0005 and ADR 0012.

macro_rules! simple_placed {
    ($Record:ident, $Names:ident, $Statuses:ident, $owner:ident,
     $SaveType:ident, $SaveResultType:ident, $Changes:ident,
     $resource_module:ident, $Resource:ident, $from_record:ident, $label:literal, $key:literal
     $(, multi($hotel:ident, $district:ident))?) => {
        use std::convert::Infallible;

        use laravel::model::{create, update};
        use laravel::str::Uuid;
        use serde::{Deserialize, Serialize};
        use serde_json::Value;

        use crate::http::resources::placed::seasonal_occurrences;
        use crate::http::resources::$resource_module::$Resource;

        use super::placed::{
            Core, Histories, Kind, KindChanges, PlacedChanges, Placements, Save, SaveResult,
            placed_record,
        };
        use super::revision::RecordType;

        $crate::models::simple_placed::simple_model!($Record, $owner, $Names, $Statuses $(, $hotel, $district)?);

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
                    owner,
                    area_id,
                    name,
                } = core;
                let park_id = $crate::models::simple_placed::simple_park_id!(owner $(, $hotel)?);
                $(
                    let $hotel = (owner.kind == crate::models::placed::OwnerKind::Hotel).then_some(owner.id);
                    let $district = (owner.kind == crate::models::placed::OwnerKind::District).then_some(owner.id);
                )?
                if let Some(mut show) = show {
                    let version = show.version + 1;
                    update!(show {
                        $(park_id, $hotel, $district,)?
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
                        $($hotel, $district,)?
                        area_id,
                        name,
                    })
                    .await
                }
            }

            async fn current(shows: Vec<Self>) -> laravel::Result<Vec<(Self, Histories, Value)>> {
                let mut placements = Placements::load(&shows).await?;
                shows
                    .into_iter()
                    .map(|show| {
                        let history = placements.histories.remove(&show.id).unwrap_or_default();
                        let view = serde_json::to_value($Resource::$from_record(
                            &show,
                            &placements,
                            &history,
                            seasonal_occurrences(placements.memberships.get(&show.id)),
                        ))?;
                        Ok((show, history, view))
                    })
                    .collect()
            }
        }
    };
}

pub(super) use simple_placed;

macro_rules! simple_model {
    ($record:ident, $owner:ident, $names:ident, $statuses:ident) => {
        #[laravel::model::model]
        pub struct $record {
            pub id: Uuid,
            pub park_id: Uuid,
            pub area_id: Option<Uuid>,
            pub name: String,
            #[default]
            pub version: i64,
            pub created_at: laravel::time::Timestamp,
            pub updated_at: laravel::time::Timestamp,
        }
        placed_record!($record, $owner, $names, $statuses);
    };
    ($record:ident, $owner:ident, $names:ident, $statuses:ident, $hotel:ident, $district:ident) => {
        #[laravel::model::model]
        pub struct $record {
            pub id: Uuid,
            pub park_id: Option<Uuid>,
            pub $hotel: Option<Uuid>,
            pub $district: Option<Uuid>,
            pub area_id: Option<Uuid>,
            pub name: String,
            #[default]
            pub version: i64,
            pub created_at: laravel::time::Timestamp,
            pub updated_at: laravel::time::Timestamp,
        }
        placed_record!($record, $owner, $names, $statuses, multi);
    };
}

macro_rules! simple_park_id {
    ($owner:ident) => {
        $owner.id
    };
    ($owner:ident, $hotel:ident) => {
        $owner.park_id()
    };
}

pub(super) use {simple_model, simple_park_id};
