//! Database constraints on Park, Area and Name History names.

use app::models::{Area, Park, ParkNameHistory};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn database_refuses_whitespace_only_park_names(_app: Application) -> laravel::Result<()> {
    for blank in ["", "   ", "\t\n"] {
        let err = create!(Park {
            name: blank.to_owned(),
            country: "GB-ENG".to_owned(),
        })
        .await
        .expect_err("whitespace-only park name should be refused by the database");
        assert!(
            err.to_string().contains("parks_name_not_blank"),
            "unexpected error for {blank:?}: {err}"
        );
    }
    Ok(())
}

#[laravel::test]
async fn database_refuses_whitespace_only_park_name_history_names(
    _app: Application,
) -> laravel::Result<()> {
    let park = create!(Park {
        name: "Hollowmere".to_owned(),
        country: "GB-ENG".to_owned(),
    })
    .await?;

    for blank in ["", "   ", "\t\n"] {
        let err = create!(ParkNameHistory {
            park_id: park.id,
            position: 0,
            name: blank.to_owned(),
        })
        .await
        .expect_err("whitespace-only name history row should be refused by the database");
        assert!(
            err.to_string()
                .contains("park_name_histories_name_not_blank"),
            "unexpected error for {blank:?}: {err}"
        );
    }
    Ok(())
}

#[laravel::test]
async fn database_refuses_whitespace_only_area_names(_app: Application) -> laravel::Result<()> {
    let park = create!(Park {
        name: "Hollowmere".to_owned(),
        country: "GB-ENG".to_owned(),
    })
    .await?;

    for blank in ["", "   ", "\t\n"] {
        let err = create!(Area {
            park_id: park.id,
            name: blank.to_owned(),
        })
        .await
        .expect_err("whitespace-only area name should be refused by the database");
        assert!(
            err.to_string().contains("areas_name_not_blank"),
            "unexpected error for {blank:?}: {err}"
        );
    }
    Ok(())
}
