use std::collections::HashSet;

use app::models::{
    CURRENT_TERMS_VERSION, Change, MeetAndGreet, MeetAndGreetNameHistory, Park, ParkNameHistory,
    ParkSave, ParkSaveResult, RecordType, Revision, RevisionState, Ride, RideNameHistory, Role,
    Show, ShowNameHistory, User, WalkThrough, WalkThroughNameHistory,
};
use app::seeders;
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::{Uuid, uuid7};
use laravel::testing::prelude::*;

async fn attractions() -> laravel::Result<[u64; 4]> {
    Ok([
        Ride::query().count().await?,
        Show::query().count().await?,
        WalkThrough::query().count().await?,
        MeetAndGreet::query().count().await?,
    ])
}

async fn name_histories() -> laravel::Result<[u64; 4]> {
    Ok([
        RideNameHistory::query().count().await?,
        ShowNameHistory::query().count().await?,
        WalkThroughNameHistory::query().count().await?,
        MeetAndGreetNameHistory::query().count().await?,
    ])
}

async fn assert_creations(
    kind: RecordType,
    ids: HashSet<Uuid>,
    system_id: i64,
) -> laravel::Result<()> {
    assert!(!ids.is_empty());
    let revisions = Revision::query()
        .filter(Revision::record_type.eq(kind))
        .get()
        .await?;
    assert_eq!(revisions.len(), ids.len());
    for revision in &revisions {
        assert_eq!(revision.contributor_id, system_id);
        assert_eq!(revision.state, RevisionState::Accepted);
        assert!(revision.accepted_at.is_some());
    }
    assert_eq!(
        revisions
            .into_iter()
            .map(|revision| revision.record_id)
            .collect::<HashSet<_>>(),
        ids
    );
    let changes = Change::query()
        .filter(Change::record_type.eq(kind))
        .get()
        .await?;
    assert_eq!(changes.len(), ids.len());
    assert_eq!(
        changes
            .into_iter()
            .map(|change| change.record_id)
            .collect::<HashSet<_>>(),
        ids
    );
    Ok(())
}

#[laravel::test]
async fn official_parks_seeds_attractions_beside_demo_parks_once(
    app: Application,
) -> laravel::Result<()> {
    seeders::database().await?;
    assert_eq!(attractions().await?, [0; 4]);
    let demo_ids: HashSet<_> = Park::query()
        .get()
        .await?
        .into_iter()
        .map(|park| park.id)
        .collect();
    let demo_alton = Park::query()
        .filter(Park::name.eq("Alton Towers"))
        .first()
        .await?
        .unwrap();
    let demo_park_histories = ParkNameHistory::query().count().await?;

    seeders::official_parks().await?;

    let alton = Park::query()
        .filter(Park::name.eq("Alton Towers"))
        .get()
        .await?;
    assert_eq!(alton.len(), 1);
    assert_eq!(alton[0].id, demo_alton.id);

    let rita = Ride::query()
        .filter(Ride::park_id.eq(alton[0].id))
        .filter(Ride::name.eq("Rita"))
        .first()
        .await?
        .expect("Rita");
    assert_eq!(rita.min_height_cm, Some(140));
    assert_eq!(rita.max_height_cm, Some(195));

    let flamingo_land = Park::query()
        .filter(Park::name.eq("Flamingo Land"))
        .first()
        .await?
        .unwrap();
    for name in ["Frog Hopper", "Voodoo"] {
        let ride = Ride::query()
            .filter(Ride::park_id.eq(flamingo_land.id))
            .filter(Ride::name.eq(name))
            .first()
            .await?
            .unwrap();
        assert_eq!(ride.min_height_cm, None);
    }

    let parks = Park::query().count().await?;
    let seeded = attractions().await?;
    assert!(seeded.iter().all(|&count| count > 0));
    assert_eq!(name_histories().await?, seeded);

    let system_id = User::system().await?.id;
    let park_ids: HashSet<_> = Park::query()
        .get()
        .await?
        .into_iter()
        .map(|park| park.id)
        .collect();
    assert!(demo_ids.is_subset(&park_ids));
    let new_parks: HashSet<_> = park_ids.difference(&demo_ids).copied().collect();
    assert_eq!(
        ParkNameHistory::query().count().await?,
        demo_park_histories + new_parks.len() as u64
    );
    assert_creations(RecordType::Park, new_parks, system_id).await?;
    macro_rules! assert_attraction_creations {
        ($Record:ident) => {
            assert_creations(
                RecordType::$Record,
                $Record::query()
                    .get()
                    .await?
                    .into_iter()
                    .map(|record| record.id)
                    .collect(),
                system_id,
            )
            .await?
        };
    }
    assert_attraction_creations!(Ride);
    assert_attraction_creations!(Show);
    assert_attraction_creations!(WalkThrough);
    assert_attraction_creations!(MeetAndGreet);

    seeders::official_parks().await?;
    assert_eq!(Park::query().count().await?, parks);
    assert_eq!(attractions().await?, seeded);
    assert_eq!(name_histories().await?, seeded);

    let admin = create!(User {
        public_id: uuid7(),
        name: "",
        email: "seed_admin@example.com",
        username: "seed_admin",
        password: Password::from("a long test password"),
        role: Role::Admin,
        review_passed_at: laravel::now(),
        email_verified_at: laravel::now(),
        terms_accepted_at: laravel::now(),
        terms_version: CURRENT_TERMS_VERSION,
    })
    .await?;
    let park = Park::query()
        .filter(Park::name.eq("Disneyland Park"))
        .filter(Park::country.eq("FR"))
        .first()
        .await?
        .unwrap();
    assert!(matches!(
        Park::save_revision(
            Some((park.id, park.version)),
            admin.id,
            ParkSave::Rename {
                name: "Renamed Disneyland Park".into(),
                first_used: None,
            }
        )
        .await?,
        ParkSaveResult::Saved(_)
    ));
    macro_rules! rename_attraction {
        ($Record:ident, $path:literal) => {{
            let record = $Record::query().first().await?.unwrap();
            let version = record.version.to_string();
            app.post(format!("/{}/{}/name", $path, record.id))
                .acting_as(&admin)
                .form([
                    ("name", "Renamed Attraction"),
                    ("operation", "rename"),
                    ("version", &version),
                ])
                .await
                .assert_status(302);
            assert_eq!(
                $Record::find(record.id).await?.unwrap().name,
                "Renamed Attraction"
            );
        }};
    }
    rename_attraction!(Ride, "rides");
    rename_attraction!(Show, "shows");
    rename_attraction!(WalkThrough, "walk-throughs");
    rename_attraction!(MeetAndGreet, "meet-and-greets");

    let revisions = Revision::query().count().await?;
    let changes = Change::query().count().await?;
    seeders::official_parks().await?;
    assert_eq!(Park::query().count().await?, parks);
    assert_eq!(attractions().await?, seeded);
    assert_eq!(Revision::query().count().await?, revisions);
    assert_eq!(Change::query().count().await?, changes);

    let untouched = Ride::query()
        .filter(Ride::version.eq(0_i64))
        .first()
        .await?
        .unwrap();
    app.command(&format!("delete-ride {} --as seed_admin", untouched.id))
        .await
        .assert_successful();
    assert!(Ride::find(untouched.id).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn official_parks_rejects_ambiguous_historical_matches(
    _app: Application,
) -> laravel::Result<()> {
    for name in ["First Park", "Second Park"] {
        let park = create!(Park {
            name,
            country: "GB-ENG"
        })
        .await?;
        create!(ParkNameHistory {
            park_id: park.id,
            position: 0,
            name: "Adventure Island",
        })
        .await?;
    }
    let error = seeders::official_parks().await.unwrap_err();
    assert!(error.to_string().contains("Multiple Park records"));
    assert_eq!(Park::query().count().await?, 2);
    Ok(())
}

#[test]
fn official_parks_lists_each_parks_own_pages() {
    let parks: serde_json::Value =
        serde_json::from_str(include_str!("../database/seeders/official_parks.json")).unwrap();
    for park in parks.as_array().unwrap() {
        let hosts: std::collections::HashSet<_> = park["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|url| {
                let url = url.as_str().unwrap();
                url.strip_prefix("https://")
                    .and_then(|rest| rest.split('/').next())
                    .unwrap_or_else(|| panic!("{url} is not an https page"))
            })
            .collect();
        assert_eq!(hosts.len(), 1, "{} should have one website", park["name"]);
    }
}

#[test]
fn official_parks_records_the_terms_read_for_each_park() {
    // See ADR 0002.
    let parks: serde_json::Value =
        serde_json::from_str(include_str!("../database/seeders/official_parks.json")).unwrap();
    for park in parks.as_array().unwrap() {
        let name = &park["name"];
        let terms = park["terms"].as_array().unwrap();
        assert!(!terms.is_empty(), "{name} should list its terms");
        for url in terms {
            assert!(url.as_str().unwrap().starts_with("https://"), "{name}");
        }
        let read_on = park["terms_read_on"].as_str().unwrap();
        assert!(
            read_on.len() == 10 && read_on.split('-').count() == 3,
            "{name} should date its terms as YYYY-MM-DD"
        );
    }
}

/// The seeder matches records by these, so a repeat would be skipped or merged into the first.
#[test]
fn official_parks_data_has_no_repeated_parks_or_attractions() {
    let parks: serde_json::Value =
        serde_json::from_str(include_str!("../database/seeders/official_parks.json")).unwrap();
    let mut seen_parks = HashSet::new();
    for park in parks.as_array().unwrap() {
        let name = park["name"].as_str().unwrap();
        let country = park["country"].as_str().unwrap();
        assert!(
            seen_parks.insert((name, country)),
            "{name} ({country}) is listed twice"
        );
        let mut seen_attractions = HashSet::new();
        for attraction in park["attractions"].as_array().unwrap() {
            let kind = attraction["kind"].as_str().unwrap();
            let attraction = attraction["name"].as_str().unwrap();
            assert!(
                seen_attractions.insert((kind, attraction)),
                "{name} lists the {kind} {attraction} twice"
            );
        }
    }
}
