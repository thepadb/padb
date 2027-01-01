//! Database constraints keeping Partial Dates canonical on history tables. See ADR 0010.

use app::models::{
    DatePrecision, Event, Occurrence, Park, ParkNameHistory, ParkStatus, ParkStatusHistory, Season,
};
use laravel::model::create;
use laravel::str::uuid7;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;

#[laravel::test]
async fn database_refuses_partial_dates_that_are_not_canonical(
    _app: Application,
) -> laravel::Result<()> {
    let park = create!(Park {
        name: "Hollowmere".to_owned(),
        country: "GB-ENG".to_owned(),
    })
    .await?;

    // Date without precision
    let err = create!(ParkStatusHistory {
        park_id: park.id,
        position: 0,
        status: ParkStatus::Operating,
        began_date: Some(Date::new(2022, 1, 1).unwrap()),
        began_precision: None,
    })
    .await
    .expect_err("began_date without began_precision should be refused");
    assert!(
        err.to_string()
            .contains("park_status_histories_began_both_or_neither"),
        "{err}"
    );

    // Precision without date
    let err = create!(ParkStatusHistory {
        park_id: park.id,
        position: 0,
        status: ParkStatus::Operating,
        began_date: None,
        began_precision: Some(DatePrecision::Year),
    })
    .await
    .expect_err("began_precision without began_date should be refused");
    assert!(
        err.to_string()
            .contains("park_status_histories_began_both_or_neither"),
        "{err}"
    );

    // Year precision with non-January 1 date
    let err = create!(ParkStatusHistory {
        park_id: park.id,
        position: 0,
        status: ParkStatus::Operating,
        began_date: Some(Date::new(2022, 6, 1).unwrap()),
        began_precision: Some(DatePrecision::Year),
    })
    .await
    .expect_err("year precision with month != 1 should be refused");
    assert!(
        err.to_string()
            .contains("park_status_histories_began_canonical"),
        "{err}"
    );

    // Month precision with non-1st day
    let err = create!(ParkStatusHistory {
        park_id: park.id,
        position: 0,
        status: ParkStatus::Operating,
        began_date: Some(Date::new(2022, 6, 15).unwrap()),
        began_precision: Some(DatePrecision::Month),
    })
    .await
    .expect_err("month precision with day != 1 should be refused");
    assert!(
        err.to_string()
            .contains("park_status_histories_began_canonical"),
        "{err}"
    );

    // Same checks on park_name_histories
    let err = create!(ParkNameHistory {
        park_id: park.id,
        position: 0,
        name: "Hollowmere".to_owned(),
        first_used_date: Some(Date::new(2022, 1, 1).unwrap()),
        first_used_precision: None,
    })
    .await
    .expect_err("first_used_date without first_used_precision should be refused");
    assert!(
        err.to_string()
            .contains("park_name_histories_first_used_both_or_neither"),
        "{err}"
    );

    let err = create!(ParkNameHistory {
        park_id: park.id,
        position: 0,
        name: "Hollowmere".to_owned(),
        first_used_date: None,
        first_used_precision: Some(DatePrecision::Month),
    })
    .await
    .expect_err("first_used_precision without first_used_date should be refused");
    assert!(
        err.to_string()
            .contains("park_name_histories_first_used_both_or_neither"),
        "{err}"
    );

    let err = create!(ParkNameHistory {
        park_id: park.id,
        position: 0,
        name: "Hollowmere".to_owned(),
        first_used_date: Some(Date::new(2022, 1, 2).unwrap()),
        first_used_precision: Some(DatePrecision::Year),
    })
    .await
    .expect_err("year precision with day != 1 should be refused");
    assert!(
        err.to_string()
            .contains("park_name_histories_first_used_canonical"),
        "{err}"
    );

    let err = create!(ParkNameHistory {
        park_id: park.id,
        position: 0,
        name: "Hollowmere".to_owned(),
        first_used_date: Some(Date::new(2022, 6, 2).unwrap()),
        first_used_precision: Some(DatePrecision::Month),
    })
    .await
    .expect_err("month precision with day != 1 should be refused");
    assert!(
        err.to_string()
            .contains("park_name_histories_first_used_canonical"),
        "{err}"
    );

    Ok(())
}

#[laravel::test]
async fn negative_positions_are_refused(_app: Application) -> laravel::Result<()> {
    let park = create!(Park {
        name: "Hollowmere".to_owned(),
        country: "GB-ENG".to_owned(),
    })
    .await?;

    let err = create!(ParkStatusHistory {
        park_id: park.id,
        position: -1,
        status: ParkStatus::Operating,
        began_date: None,
        began_precision: None,
    })
    .await
    .expect_err("a negative Status History position should be refused");
    assert!(
        err.to_string()
            .contains("park_status_histories_position_not_negative"),
        "{err}"
    );

    let err = create!(ParkNameHistory {
        park_id: park.id,
        position: -1,
        name: "Hollowmere Park".to_owned(),
    })
    .await
    .expect_err("a negative Name History position should be refused");
    assert!(
        err.to_string()
            .contains("park_name_histories_position_not_negative"),
        "{err}"
    );

    Ok(())
}

#[laravel::test]
async fn database_refuses_occurrence_dates_that_are_not_canonical(
    _app: Application,
) -> laravel::Result<()> {
    let park = create!(Park {
        name: "Hollowmere".to_owned(),
        country: "GB-ENG".to_owned(),
    })
    .await?;
    let event = create!(Event {
        id: uuid7(),
        name: "Fright Nights".to_owned(),
        park_id: park.id,
        season: Season::Halloween,
    })
    .await?;
    let date = |month, day| Date::new(2022, month, day).unwrap();
    let year = DatePrecision::Year;
    let month = DatePrecision::Month;

    for (start, start_precision, end_date, end_precision, constraint) in [
        (date(6, 1), year, None, None, "occurrences_start_canonical"),
        (date(6, 2), month, None, None, "occurrences_start_canonical"),
        (
            date(1, 1),
            year,
            Some(date(6, 1)),
            Some(year),
            "occurrences_end_canonical",
        ),
        (
            date(1, 1),
            year,
            Some(date(6, 2)),
            Some(month),
            "occurrences_end_canonical",
        ),
        (
            date(1, 1),
            year,
            Some(date(1, 1)),
            None,
            "occurrences_end_both_or_neither",
        ),
        (
            date(1, 1),
            year,
            None,
            Some(year),
            "occurrences_end_both_or_neither",
        ),
    ] {
        let err = create!(Occurrence {
            id: uuid7(),
            event_id: event.id,
            position: 0,
            start_date: start,
            start_precision,
            end_date,
            end_precision,
        })
        .await
        .expect_err(constraint);
        assert!(err.to_string().contains(constraint), "{err}");
    }
    Ok(())
}
