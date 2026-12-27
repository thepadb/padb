use app::models::{
    ApiKey, Area, Change, Dump, Event, EventName, Manufacturer, ManufacturerNameHistory,
    Occurrence, OccurrenceMember, Operator, OperatorNameHistory, Park, ParkNameHistory,
    ParkOperatorHistory, ParkStatusHistory, Revision, Ride, RideCoaster, RideModel,
    RideModelCoaster, RideModelNameHistory, RideNameHistory, RideStatusHistory, Show,
    ShowNameHistory, ShowStatusHistory, User,
};
use app::models::{
    MeetAndGreet, MeetAndGreetNameHistory, MeetAndGreetStatusHistory, Resort, ResortNameHistory,
    ResortStatusHistory, Restaurant, RestaurantName, RestaurantStatus, Shop, ShopName, ShopStatus,
    WalkThrough, WalkThroughNameHistory, WalkThroughStatusHistory,
};
use laravel::db;
use laravel::model::Model;
use laravel::testing::prelude::*;

#[derive(Debug, db::FromRow)]
struct Column {
    column_name: String,
    is_nullable: bool,
}

async fn check<M: Model>(generated_non_nullable: &[&str]) -> laravel::Result<Vec<String>> {
    let table = M::META.table;
    let columns: Vec<Column> = db::query!(
        "SELECT column_name::text, is_nullable = 'YES' AS is_nullable
         FROM information_schema.columns
         WHERE table_schema = current_schema() AND table_name = {table}"
    )
    .select_as()
    .await?;
    if columns.is_empty() {
        return Ok(vec![format!("{table}: no such table")]);
    }

    let mut problems = Vec::new();
    for field in M::META.columns {
        let expected_nullable = !field.required && !generated_non_nullable.contains(&field.name);
        match columns
            .iter()
            .find(|column| column.column_name == field.name)
        {
            None => problems.push(format!("{table}.{}: missing from the database", field.name)),
            Some(column) if column.is_nullable != expected_nullable => problems.push(format!(
                "{table}.{}: database nullable is {}, expected {expected_nullable}",
                field.name, column.is_nullable
            )),
            _ => {}
        }
    }
    for column in columns {
        if !M::META
            .columns
            .iter()
            .any(|field| field.name == column.column_name)
        {
            problems.push(format!(
                "{table}.{}: missing from the model",
                column.column_name
            ));
        }
    }
    Ok(problems)
}

#[laravel::test]
async fn models_match_the_schema(_app: Application) -> laravel::Result<()> {
    // The framework excludes generated keys, timestamps and defaults from required create inputs.
    let mut problems = Vec::new();
    problems.extend(
        check::<User>(&["id", "created_at", "updated_at", "session_version", "role"]).await?,
    );
    problems.extend(check::<ApiKey>(&["id", "created_at"]).await?);
    problems.extend(check::<Dump>(&["id", "created_at"]).await?);
    problems.extend(check::<Park>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<Area>(&["id"]).await?);
    // No model type reads `xid8`; the database fills it.
    problems.extend(
        check::<Change>(&["id"])
            .await?
            .into_iter()
            .filter(|problem| problem != "changes.transaction_id: missing from the model"),
    );
    problems.extend(check::<ParkStatusHistory>(&["id"]).await?);
    problems.extend(check::<ParkNameHistory>(&["id"]).await?);
    problems.extend(check::<Resort>(&["id", "created_at", "updated_at", "version"]).await?);
    problems
        .extend(check::<app::models::Hotel>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<app::models::HotelNameHistory>(&["id"]).await?);
    problems.extend(check::<app::models::HotelStatusHistory>(&["id"]).await?);
    problems.extend(
        check::<app::models::District>(&["id", "created_at", "updated_at", "version"]).await?,
    );
    problems.extend(check::<app::models::DistrictNameHistory>(&["id"]).await?);
    problems.extend(check::<app::models::DistrictStatusHistory>(&["id"]).await?);
    problems.extend(check::<ResortNameHistory>(&["id"]).await?);
    problems.extend(check::<app::models::ResortOperatorHistory>(&["id"]).await?);
    problems.extend(check::<ResortStatusHistory>(&["id"]).await?);
    problems.extend(check::<Manufacturer>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<ManufacturerNameHistory>(&["id"]).await?);
    problems.extend(check::<Operator>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<OperatorNameHistory>(&["id"]).await?);
    problems.extend(check::<ParkOperatorHistory>(&["id"]).await?);
    problems.extend(check::<Ride>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<RideCoaster>(&["ride_id", "category"]).await?);
    problems.extend(check::<RideNameHistory>(&["id"]).await?);
    problems.extend(check::<RideStatusHistory>(&["id"]).await?);
    problems.extend(check::<RideModel>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<RideModelCoaster>(&["ride_model_id", "category"]).await?);
    problems.extend(check::<RideModelNameHistory>(&["id"]).await?);
    problems.extend(check::<Show>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<ShowNameHistory>(&["id"]).await?);
    problems.extend(check::<ShowStatusHistory>(&["id"]).await?);
    problems.extend(check::<MeetAndGreet>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<MeetAndGreetNameHistory>(&["id"]).await?);
    problems.extend(check::<MeetAndGreetStatusHistory>(&["id"]).await?);
    problems.extend(check::<WalkThrough>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<WalkThroughNameHistory>(&["id"]).await?);
    problems.extend(check::<WalkThroughStatusHistory>(&["id"]).await?);
    problems.extend(check::<Restaurant>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<RestaurantName>(&["id"]).await?);
    problems.extend(check::<RestaurantStatus>(&["id"]).await?);
    problems.extend(check::<Shop>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<ShopName>(&["id"]).await?);
    problems.extend(check::<ShopStatus>(&["id"]).await?);
    problems.extend(check::<Event>(&["id", "created_at", "updated_at", "version"]).await?);
    problems.extend(check::<Occurrence>(&["id"]).await?);
    problems.extend(check::<OccurrenceMember>(&["id"]).await?);
    problems.extend(check::<EventName>(&["id"]).await?);
    problems.extend(
        check::<Revision>(&[
            "id",
            "created_at",
            "state",
            "superseded_fields",
            "kept_fields",
            "rejected_with_record",
            "counts_as_rejection",
        ])
        .await?,
    );
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
    Ok(())
}
