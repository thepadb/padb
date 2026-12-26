use laravel::db::col;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::models::{District, Hotel, Park, Restaurant, Shop};

// See ADR 0007.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum OwnerKind {
    Park,
    Hotel,
    District,
}

impl OwnerKind {
    pub fn column(self) -> &'static str {
        match self {
            Self::Park => "park_id",
            Self::Hotel => "hotel_id",
            Self::District => "district_id",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Park => "Park",
            Self::Hotel => "Hotel",
            Self::District => "District",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Owner {
    pub kind: OwnerKind,
    pub id: Uuid,
}

impl Owner {
    pub fn park(id: Uuid) -> Self {
        Self {
            kind: OwnerKind::Park,
            id,
        }
    }

    pub fn park_id(self) -> Option<Uuid> {
        (self.kind == OwnerKind::Park).then_some(self.id)
    }

    pub(super) async fn lock_name(self) -> laravel::Result<Option<String>> {
        macro_rules! name {
            ($model:ident) => {
                $model::query()
                    .filter($model::id.eq(self.id))
                    .shared_lock()
                    .first()
                    .await?
                    .map(|record| record.name)
            };
        }
        Ok(match self.kind {
            OwnerKind::Park => name!(Park),
            OwnerKind::Hotel => name!(Hotel),
            OwnerKind::District => name!(District),
        })
    }

    pub(crate) async fn check_remove(self) -> laravel::Result<()> {
        let restaurants = Restaurant::query()
            .filter(col(self.kind.column()).eq(self.id))
            .order_by(Restaurant::name)
            .get()
            .await?;
        let shops = Shop::query()
            .filter(col(self.kind.column()).eq(self.id))
            .order_by(Shop::name)
            .get()
            .await?;
        let what = match (restaurants.is_empty(), shops.is_empty()) {
            (true, true) => return Ok(()),
            (true, false) => "Shops",
            (false, true) => "Restaurants",
            (false, false) => "Restaurants and Shops",
        };
        let names: Vec<_> = restaurants
            .into_iter()
            .map(|record| record.name)
            .chain(shops.into_iter().map(|record| record.name))
            .collect();
        let kind = self.kind.label();
        laravel::validation::invalid!(
            revision => format!("This {kind} still has {what}: {}. Remove them or change their owners before removing the {kind}.", names.join(", "))
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub(super) struct NamedOwner {
    #[serde(rename = "type")]
    pub kind: OwnerKind,
    pub id: Uuid,
    pub name: String,
}

impl NamedOwner {
    pub fn owner(&self) -> Owner {
        Owner {
            kind: self.kind,
            id: self.id,
        }
    }
}
