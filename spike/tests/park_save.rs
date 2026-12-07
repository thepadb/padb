// PROTOTYPE: the save path and the model types round-trip on Postgres.
use app::models::*;
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn renaming_a_park_records_a_revision_and_applies_it(_app: Application) {
    let user = app::models::User::factory().create().await.unwrap();
    let contributor = create!(Contributor { user_id: user.id as i64, username: "coaster_fan", role: Role::Contributor })
        .await
        .unwrap();
    let park = create!(Park { name: "Alton Towers", country: "GB" }).await.unwrap();
    assert_eq!(park.id.get_version_num(), 7, "UUIDv7 key");
    create!(ParkName { park_id: park.id, position: 0, name: "Alton Towers", first_used_precision: Some(DatePrecision::Year) })
        .await
        .unwrap();

    let revision = rename_park(&contributor, park.id, "Alton Towers Resort").await.unwrap();

    assert_eq!(Park::find(park.id).await.unwrap().unwrap().name, "Alton Towers Resort");
    let stored = Revision::find(revision.id).await.unwrap().unwrap();
    assert_eq!(stored.record_type, RecordType::Park);
    assert_eq!(stored.changes["name"]["from"], "Alton Towers");
    assert_eq!(stored.superseded_fields, Json(Vec::<String>::new()));
}

#[laravel::test]
async fn a_failed_save_rolls_back_its_revision(_app: Application) {
    let user = app::models::User::factory().create().await.unwrap();
    let contributor = create!(Contributor { user_id: user.id as i64, username: "coaster_fan", role: Role::Contributor })
        .await
        .unwrap();
    let park = create!(Park { name: "Alton Towers", country: "GB" }).await.unwrap();

    // Blank names break the parks_name_not_blank check after the Revision is written.
    assert!(rename_park(&contributor, park.id, "   ").await.is_err());

    assert_eq!(Revision::query().count().await.unwrap(), 0);
    assert_eq!(Park::find(park.id).await.unwrap().unwrap().name, "Alton Towers");
}

