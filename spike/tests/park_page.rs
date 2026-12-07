// PROTOTYPE
use app::models::*;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_park_page_shows_the_park(app: Application) {
    let park = create!(Park { name: "Alton Towers", country: "GB" }).await.unwrap();
    create!(ParkName { park_id: park.id, position: 0, name: "Alton Towers" }).await.unwrap();
    app.get(&format!("/parks/{}", park.id))
        .await
        .assert_inertia()
        .component("Parks/Show")
        .equals("park.name", "Alton Towers")
        .has_count("names", 1);
}
