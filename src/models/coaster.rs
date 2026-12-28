use std::collections::HashMap;

use laravel::model::{create, model, update};
use laravel::str::Uuid;
use serde::{Deserialize, Serialize};

use super::Category;
use super::revision::FieldChange;

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoasterStats {
    pub height_m: Option<f64>,
    pub drop_m: Option<f64>,
    pub length_m: Option<f64>,
    pub top_speed_kmh: Option<f64>,
    pub inversions: Option<i32>,
    pub launched: Option<bool>,
}

impl CoasterStats {
    pub(crate) fn is_empty(self) -> bool {
        self == Self::default()
    }

    pub(crate) fn validate(self) -> laravel::Result<Self> {
        for (field, value) in [
            ("height_m", self.height_m),
            ("drop_m", self.drop_m),
            ("length_m", self.length_m),
            ("top_speed_kmh", self.top_speed_kmh),
        ] {
            if value.is_some_and(|n| !n.is_finite() || n <= 0.0) {
                laravel::validation::invalid!(field.to_owned() => "Enter a number above 0.");
            }
        }
        if self.inversions.is_some_and(|n| n < 0) {
            laravel::validation::invalid!(inversions => "Enter a whole number of 0 or more.");
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub(super) struct CoasterChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    height_m: Option<FieldChange<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    drop_m: Option<FieldChange<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    length_m: Option<FieldChange<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_speed_kmh: Option<FieldChange<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inversions: Option<FieldChange<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    launched: Option<FieldChange<bool>>,
}

impl CoasterChanges {
    pub(super) fn between(from: CoasterStats, to: CoasterStats) -> Self {
        fn change<T: PartialEq>(from: Option<T>, to: Option<T>) -> Option<FieldChange<T>> {
            (from != to).then_some(FieldChange { from, to })
        }
        Self {
            height_m: change(from.height_m, to.height_m),
            drop_m: change(from.drop_m, to.drop_m),
            length_m: change(from.length_m, to.length_m),
            top_speed_kmh: change(from.top_speed_kmh, to.top_speed_kmh),
            inversions: change(from.inversions, to.inversions),
            launched: change(from.launched, to.launched),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    pub(super) fn plan(
        &self,
        mut stats: CoasterStats,
        target_is_coaster: bool,
        undo: bool,
        eligible: impl Fn(&str) -> bool,
        was_skipped: impl Fn(&str) -> bool,
    ) -> (CoasterStats, Vec<String>) {
        fn apply<T: Copy + PartialEq>(
            value: &mut Option<T>,
            change: &FieldChange<T>,
            undo: bool,
            target_is_coaster: bool,
        ) -> bool {
            let (from, to) = if undo {
                (change.to, change.from)
            } else {
                (change.from, change.to)
            };
            if *value != from || (to.is_some() && !target_is_coaster) {
                return false;
            }
            *value = to;
            true
        }
        let mut skipped = Vec::new();
        macro_rules! plan_field {
            ($field:ident) => {
                if let Some(change) = &self.$field {
                    let field = stringify!($field);
                    if !was_skipped(field)
                        && !(eligible(field)
                            && apply(&mut stats.$field, change, undo, target_is_coaster))
                    {
                        skipped.push(field.to_owned());
                    }
                }
            };
        }
        plan_field!(height_m);
        plan_field!(drop_m);
        plan_field!(length_m);
        plan_field!(top_speed_kmh);
        plan_field!(inversions);
        plan_field!(launched);
        (stats, skipped)
    }
}

// See ADR 0005.
#[model]
pub struct RideCoaster {
    #[key]
    pub ride_id: Uuid,
    #[default]
    pub category: Category,
    pub height_m: Option<f64>,
    pub drop_m: Option<f64>,
    pub length_m: Option<f64>,
    pub top_speed_kmh: Option<f64>,
    pub inversions: Option<i32>,
    pub launched: Option<bool>,
}

impl RideCoaster {
    pub(crate) async fn load_stats(ids: Vec<Uuid>) -> laravel::Result<HashMap<Uuid, CoasterStats>> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        Ok(Self::query()
            .filter(Self::ride_id.is_in(ids))
            .get()
            .await?
            .into_iter()
            .map(|row| {
                (
                    row.ride_id,
                    CoasterStats {
                        height_m: row.height_m,
                        drop_m: row.drop_m,
                        length_m: row.length_m,
                        top_speed_kmh: row.top_speed_kmh,
                        inversions: row.inversions,
                        launched: row.launched,
                    },
                )
            })
            .collect())
    }

    pub(crate) async fn write(id: Uuid, stats: CoasterStats) -> laravel::Result<()> {
        if stats.is_empty() {
            Self::query().filter(Self::ride_id.eq(id)).delete().await?;
        } else if let Some(mut row) = Self::find(id).await? {
            update!(row {
                height_m: stats.height_m,
                drop_m: stats.drop_m,
                length_m: stats.length_m,
                top_speed_kmh: stats.top_speed_kmh,
                inversions: stats.inversions,
                launched: stats.launched,
            })
            .await?;
        } else {
            create!(RideCoaster {
                ride_id: id,
                height_m: stats.height_m,
                drop_m: stats.drop_m,
                length_m: stats.length_m,
                top_speed_kmh: stats.top_speed_kmh,
                inversions: stats.inversions,
                launched: stats.launched,
            })
            .await?;
        }
        Ok(())
    }
}

// See ADR 0005.
#[model]
pub struct RideModelCoaster {
    #[key]
    pub ride_model_id: Uuid,
    #[default]
    pub category: Category,
    pub height_m: Option<f64>,
    pub drop_m: Option<f64>,
    pub length_m: Option<f64>,
    pub top_speed_kmh: Option<f64>,
    pub inversions: Option<i32>,
    pub launched: Option<bool>,
}

impl RideModelCoaster {
    pub(crate) async fn load_stats(ids: Vec<Uuid>) -> laravel::Result<HashMap<Uuid, CoasterStats>> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        Ok(Self::query()
            .filter(Self::ride_model_id.is_in(ids))
            .get()
            .await?
            .into_iter()
            .map(|row| {
                (
                    row.ride_model_id,
                    CoasterStats {
                        height_m: row.height_m,
                        drop_m: row.drop_m,
                        length_m: row.length_m,
                        top_speed_kmh: row.top_speed_kmh,
                        inversions: row.inversions,
                        launched: row.launched,
                    },
                )
            })
            .collect())
    }

    pub(crate) async fn write(id: Uuid, stats: CoasterStats) -> laravel::Result<()> {
        if stats.is_empty() {
            Self::query()
                .filter(Self::ride_model_id.eq(id))
                .delete()
                .await?;
        } else if let Some(mut row) = Self::find(id).await? {
            update!(row {
                height_m: stats.height_m,
                drop_m: stats.drop_m,
                length_m: stats.length_m,
                top_speed_kmh: stats.top_speed_kmh,
                inversions: stats.inversions,
                launched: stats.launched,
            })
            .await?;
        } else {
            create!(RideModelCoaster {
                ride_model_id: id,
                height_m: stats.height_m,
                drop_m: stats.drop_m,
                length_m: stats.length_m,
                top_speed_kmh: stats.top_speed_kmh,
                inversions: stats.inversions,
                launched: stats.launched,
            })
            .await?;
        }
        Ok(())
    }
}
