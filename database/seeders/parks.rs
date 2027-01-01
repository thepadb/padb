use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Area, Park, ParkNameHistory, ParkStatus, ParkStatusHistory, PartialDate};

struct DemoPark {
    name: &'static str,
    country: &'static str,
    status_history: &'static [(ParkStatus, Option<&'static str>)],
    name_history: &'static [(&'static str, Option<&'static str>)],
    areas: &'static [&'static str],
}

const DEMO_PARKS: &[DemoPark] = &[
    DemoPark {
        name: "Alton Towers",
        country: "GB-ENG",
        status_history: &[(ParkStatus::Operating, Some("1980-04-04"))],
        name_history: &[
            ("Alton Park", Some("1924")),
            ("Alton Towers", Some("1980-04")),
        ],
        areas: &[
            "Towers Street",
            "Mutiny Bay",
            "Katanga Canyon",
            "Gloomy Wood",
            "Forbidden Valley",
            "Dark Forest",
            "X-Sector",
        ],
    },
    DemoPark {
        name: "Camelot Theme Park",
        country: "GB-ENG",
        status_history: &[
            (ParkStatus::Operating, Some("1983-05")),
            (ParkStatus::Closed, Some("2012-09-02")),
            (ParkStatus::Sbno, Some("2012-09")),
        ],
        name_history: &[("Camelot Theme Park", Some("1983-05"))],
        areas: &["Land of the Brave", "Avalon"],
    },
    DemoPark {
        name: "Europa-Park",
        country: "DE",
        status_history: &[(ParkStatus::Operating, Some("1975-07-12"))],
        name_history: &[("Europa-Park", Some("1975-07-12"))],
        areas: &["Germany", "France", "Iceland", "Croatia"],
    },
    DemoPark {
        name: "Phantasialand",
        country: "DE",
        status_history: &[(ParkStatus::Operating, Some("1967-04-30"))],
        name_history: &[("Phantasialand", Some("1967-04-30"))],
        areas: &["Berlin", "Deep in Africa", "Klugheim", "Rookburgh"],
    },
    DemoPark {
        name: "Efteling",
        country: "NL",
        status_history: &[(ParkStatus::Operating, Some("1952-05-31"))],
        name_history: &[
            ("Natuurpark de Efteling", Some("1952-05-31")),
            ("Efteling", Some("1978")),
        ],
        areas: &["Marerijk", "Reizenrijk", "Ruigrijk", "Anderrijk"],
    },
    DemoPark {
        name: "Disneyland Park",
        country: "FR",
        status_history: &[(ParkStatus::Operating, Some("1992-04-12"))],
        name_history: &[
            ("Euro Disneyland", Some("1992-04-12")),
            ("Disneyland Paris", Some("1994-10")),
            ("Disneyland Park", Some("2002-03")),
        ],
        areas: &[
            "Main Street, U.S.A.",
            "Frontierland",
            "Adventureland",
            "Fantasyland",
            "Discoveryland",
        ],
    },
    DemoPark {
        name: "Cedar Point",
        country: "US",
        status_history: &[(ParkStatus::Operating, Some("1870"))],
        name_history: &[("Cedar Point", Some("1870"))],
        areas: &["Midway", "Frontier Town", "Boardwalk"],
    },
    DemoPark {
        name: "Tivoli Gardens",
        country: "DK",
        status_history: &[(ParkStatus::Operating, Some("1843-08-15"))],
        name_history: &[("Tivoli Gardens", Some("1843-08-15"))],
        areas: &[],
    },
    DemoPark {
        name: "Liseberg",
        country: "SE",
        status_history: &[(ParkStatus::Operating, Some("1923-05-08"))],
        name_history: &[("Liseberg", Some("1923-05-08"))],
        areas: &["Luna Park", "Rabbit Land"],
    },
    DemoPark {
        name: "Fuji-Q Highland",
        country: "JP",
        status_history: &[(ParkStatus::Operating, Some("1969"))],
        name_history: &[("Fuji-Q Highland", Some("1969"))],
        areas: &["Thomas Land"],
    },
];

/// Seed demo Parks, skipping any that already exist by name.
#[seeder]
pub async fn parks() -> laravel::Result<()> {
    for demo in DEMO_PARKS {
        if Park::query()
            .filter(Park::name.eq(demo.name))
            .first()
            .await?
            .is_some()
        {
            continue;
        }

        let park = create!(Park {
            name: demo.name.to_owned(),
            country: demo.country.to_owned(),
        })
        .await?;

        for (position, &(status, began)) in demo.status_history.iter().enumerate() {
            let (began_date, began_precision) = began
                .map(|raw| {
                    PartialDate::parse(raw)
                        .expect("valid demo began date")
                        .to_stored()
                })
                .unzip();
            create!(ParkStatusHistory {
                park_id: park.id,
                position: position as i32,
                status,
                began_date,
                began_precision,
            })
            .await?;
        }

        for (position, &(name, first_used)) in demo.name_history.iter().enumerate() {
            let (first_used_date, first_used_precision) = first_used
                .map(|raw| {
                    PartialDate::parse(raw)
                        .expect("valid demo first_used date")
                        .to_stored()
                })
                .unzip();
            create!(ParkNameHistory {
                park_id: park.id,
                position: position as i32,
                name: name.to_owned(),
                first_used_date,
                first_used_precision,
            })
            .await?;
        }

        for &area_name in demo.areas {
            create!(Area {
                park_id: park.id,
                name: area_name.to_owned(),
            })
            .await?;
        }
    }

    Ok(())
}
