//! Public views and read queries for Park-placed kinds with no fields of their own. See ADR 0025.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::models::placed::{Owner, OwnerKind};

use super::restaurant::{RestaurantSummaryResource, list_owner_restaurants};
use super::shop::{ShopSummaryResource, list_owner_shops};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OwnerResource {
    #[serde(rename = "type")]
    pub(crate) kind: OwnerKind,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct OwnedBusinesses {
    pub restaurants: Vec<RestaurantSummaryResource>,
    pub shops: Vec<ShopSummaryResource>,
}

impl OwnedBusinesses {
    pub(crate) async fn load(owner: Owner) -> laravel::Result<Self> {
        Ok(Self {
            restaurants: list_owner_restaurants(owner).await?,
            shops: list_owner_shops(owner).await?,
        })
    }
}

macro_rules! simple_placed_resources {
    ($Show:ident, $ShowStatusHistory:ident, $ShowSummaryResource:ident, $ShowResource:ident, $ShowPageResource:ident, $BrowseShow:ident, $BrowseShowPage:ident, $browse_shows:ident, $from_show:ident, $current_show:ident, $list_shows:ident, $list_park_shows:ident, $load_show_resources:ident, $show_id:ident, $shows:ident, $table:literal $(, $OwnerResource:ident, $list_owner_shows:ident)?) => {
        use std::collections::HashMap;

        use laravel::db::{self, col};
        use laravel::str::Uuid;
        use schemars::JsonSchema;
        use serde::{Deserialize, Serialize};

        use crate::http::resources::event::SeasonalOccurrenceResource;
        use crate::http::resources::placed::{name_history, seasonal_occurrences, status_history};
        use crate::http::resources::ride::RideParkResource;
        use crate::http::resources::{
            AreaResource, DEFAULT_LIMIT, NameHistoryEntryResource, StatusHistoryEntryResource,
        };
        use crate::models::placed::{Histories, Placements};
        use crate::models::{ParkStatus, $Show, $ShowStatusHistory};
        $(
            use crate::http::resources::simple_placed::$OwnerResource;
            use crate::models::placed::{Owner, OwnerKind};
        )?

        /// Summary shown on the Park sheet.
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        pub struct $ShowSummaryResource {
            pub id: String,
            pub name: String,
            pub area_id: Option<String>,
            pub status: Option<ParkStatus>,
        }

        /// The current record as exposed by the public API and Inertia pages.
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        pub struct $ShowResource {
            /// UUIDv7 identifier.
            pub id: String,
            /// Current name.
            pub name: String,
            /// The Park this record belongs to.
            pub park: super::simple_placed::park_resource_type!(RideParkResource $(, $OwnerResource)?),
            $(pub owner: $OwnerResource,)?
            /// Optional Area within the Park.
            pub area: Option<AreaResource>,
            /// Status History in saved order.
            pub status_history: Vec<StatusHistoryEntryResource>,
            /// Name History in saved order; the last entry is the current name.
            pub name_history: Vec<NameHistoryEntryResource>,
            /// Whether it's Seasonal: an Occurrence lists it as a member.
            pub seasonal: bool,
            /// The Occurrences it ran in, by start.
            pub occurrences: Vec<SeasonalOccurrenceResource>,
        }

        /// One page of records.
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        pub struct $ShowPageResource {
            /// Records on this page, oldest first.
            pub $shows: Vec<$ShowResource>,
            /// Cursor to pass as `after` for the next page, or null when the list ends.
            pub next: Option<String>,
        }

        #[derive(Serialize, JsonSchema)]
        pub struct $BrowseShow {
            id: String,
            name: String,
        }

        #[derive(Default, Serialize, JsonSchema)]
        pub struct $BrowseShowPage {
            $shows: Vec<$BrowseShow>,
            next: Option<String>,
        }

        pub async fn $browse_shows(
            park: Uuid,
            after: Option<Uuid>,
        ) -> laravel::Result<$BrowseShowPage> {
            let mut query = db::table($table)
                .select(["id", "name"])
                .filter(col("park_id").eq(park));
            if let Some(after) = after {
                query = query.filter(col("id").gt(after));
            }
            let mut rows: Vec<(Uuid, String)> =
                query.order_by("id").limit(DEFAULT_LIMIT + 1).get().await?;
            let has_more = rows.len() > DEFAULT_LIMIT as usize;
            rows.truncate(DEFAULT_LIMIT as usize);
            let next = rows
                .last()
                .filter(|_| has_more)
                .map(|(id, _)| id.to_string());
            let $shows = rows
                .into_iter()
                .map(|(id, name)| $BrowseShow {
                    id: id.to_string(),
                    name,
                })
                .collect();
            Ok($BrowseShowPage { $shows, next })
        }

        impl $ShowResource {
            pub(crate) fn $from_show(
                show: &$Show,
                placements: &Placements,
                histories: &Histories,
                occurrences: Vec<SeasonalOccurrenceResource>,
            ) -> Self {
                let location = crate::models::placed::Placed::owner(show);
                let park = RideParkResource {
                    id: location.id.to_string(),
                    name: placements.parks.get(&location.id).cloned().unwrap_or_default(),
                };
                $(let park = super::simple_placed::park_resource!(park, location, $OwnerResource);)?
                let area_name = show.area_id.and_then(|id| placements.areas.get(&id));
                Self {
                    id: show.id.to_string(),
                    name: show.name.clone(),
                    park,
                    $(
                        owner: $OwnerResource {
                            kind: location.kind,
                            id: location.id.to_string(),
                            name: match location.kind {
                                OwnerKind::Park => &placements.parks,
                                OwnerKind::Hotel => &placements.hotels,
                                OwnerKind::District => &placements.districts,
                            }.get(&location.id).cloned().unwrap_or_default(),
                        },
                    )?
                    area: show.area_id.zip(area_name).map(|(id, name)| AreaResource {
                        id: id.to_string(),
                        name: name.to_owned(),
                    }),
                    status_history: status_history(histories),
                    name_history: name_history(histories),
                    seasonal: !occurrences.is_empty(),
                    occurrences,
                }
            }
        }

        pub async fn $current_show(id: Uuid) -> laravel::Result<Option<($ShowResource, i64)>> {
            let Some(show) = $Show::find(id).await? else {
                return Ok(None);
            };
            let version = show.version;
            let mut resources = $load_show_resources(vec![show]).await?;
            let Some(resource) = resources.pop() else {
                return Ok(None);
            };
            Ok(Some((resource, version)))
        }

        pub async fn $list_shows(
            after: Option<Uuid>,
            limit: u64,
            park: Option<Uuid>,
        ) -> laravel::Result<$ShowPageResource> {
            let mut query = $Show::query();
            if let Some(park) = park {
                query = query.filter($Show::park_id.eq(park));
            }
            if let Some(after) = after {
                query = query.filter($Show::id.gt(after));
            }
            let mut rows = query.order_by($Show::id).limit(limit + 1).get().await?;
            let has_more = rows.len() > limit as usize;
            rows.truncate(limit as usize);
            let next = rows
                .last()
                .filter(|_| has_more)
                .map(|show| show.id.to_string());
            let $shows = $load_show_resources(rows).await?;
            Ok($ShowPageResource { $shows, next })
        }

        pub async fn $list_park_shows(park_id: Uuid) -> laravel::Result<Vec<$ShowSummaryResource>> {
            list_at("park_id", park_id).await
        }

        $(
            pub(crate) async fn $list_owner_shows(owner: Owner) -> laravel::Result<Vec<$ShowSummaryResource>> {
                list_at(owner.kind.column(), owner.id).await
            }
        )?

        async fn list_at(column: &str, owner_id: Uuid) -> laravel::Result<Vec<$ShowSummaryResource>> {
            let $shows = $Show::query()
                .filter(col(column).eq(owner_id))
                .order_by($Show::name)
                .order_by($Show::id)
                .get()
                .await?;
            if $shows.is_empty() {
                return Ok(Vec::new());
            }
            let ids: Vec<Uuid> = $shows.iter().map(|show| show.id).collect();
            let statuses = $ShowStatusHistory::query()
                .filter($ShowStatusHistory::$show_id.is_in(ids))
                .order_by($ShowStatusHistory::position)
                .get()
                .await?;
            let mut current_status: HashMap<Uuid, ParkStatus> = HashMap::new();
            for entry in statuses {
                current_status.insert(entry.$show_id, entry.status);
            }
            Ok($shows
                .into_iter()
                .map(|show| $ShowSummaryResource {
                    id: show.id.to_string(),
                    name: show.name,
                    area_id: show.area_id.map(|id| id.to_string()),
                    status: current_status.get(&show.id).copied(),
                })
                .collect())
        }

        pub async fn $load_show_resources(
            $shows: Vec<$Show>,
        ) -> laravel::Result<Vec<$ShowResource>> {
            if $shows.is_empty() {
                return Ok(Vec::new());
            }
            let placements = Placements::load(&$shows).await?;
            Ok($shows
                .iter()
                .map(|show| {
                    let history = placements.histories.get(&show.id).cloned().unwrap_or_default();
                    let occurrences = seasonal_occurrences(placements.memberships.get(&show.id));
                    $ShowResource::$from_show(show, &placements, &history, occurrences)
                })
                .collect())
        }
    };
}

pub(super) use simple_placed_resources;

macro_rules! park_resource_type {
    ($park:ident) => { $park };
    ($park:ident, $owner:ident) => { Option<$park> };
}

macro_rules! park_resource {
    ($park:ident, $location:ident) => {
        $park
    };
    ($park:ident, $location:ident, $owner:ident) => {
        $location.park_id().map(|_| $park)
    };
}

pub(super) use park_resource;
pub(crate) use park_resource_type;
