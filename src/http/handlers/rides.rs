//! Web pages and form handlers for Rides. See ADR 0004, ADR 0014 and ADR 0025.

use laravel::auth::{Auth, Authenticated};
use laravel::head::{self, Head};
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::str::Uuid;
use laravel::url;
use laravel::validation::{Sometimes, ValidRequest, invalid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http::resources::manufacturer::ManufacturerRefResource;
use crate::http::resources::park::{BrowsePark, BrowseParkPage, browse_park};
use crate::http::resources::ride::{
    BrowseRidePage, RideParkResource, RideResource, browse_rides, current_ride,
};
use crate::http::resources::ride_model::{RideModelOption, list_options};
use crate::http::resources::{
    AreaResource, DEFAULT_LIMIT, RevisionPage, RevisionScope, list_revisions, record_removed_at,
};
use crate::models::{
    Category, CoasterStats, Manufacturer, NewRide, Park, RecordType, Revision, RevisionState, Ride,
    RideDetailsChange, RideRefusal, RideSave, RideSaveResult, User, save,
};

use super::accounts::sign_in_page;
use super::not_found;
use super::onboarding::accept_terms_page;
use super::parks::{ParkSlugPath, park_json, parse_park_id};
use super::placed::{
    self, ChangeName, ChangeNameHistory, ChangeStatus, ChangeStatusHistory, NewPlacement,
    area_change, load_park_areas, park_change,
};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RidePath {
    pub ride: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Rides/Show")]
pub struct RideShowProps {
    ride: RideResource,
    browse_park: Option<BrowsePark>,
    browse_parks: Option<BrowseParkPage>,
    browse_rides: Option<BrowseRidePage>,
    areas: Vec<AreaResource>,
    manufacturers: Vec<ManufacturerRefResource>,
    ride_models: Vec<RideModelOption>,
    version: String,
    revisions: RevisionPage,
    pending_revisions: u64,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Rides/New")]
pub struct RideNewProps {
    park: RideParkResource,
    areas: Vec<AreaResource>,
    manufacturers: Vec<ManufacturerRefResource>,
    ride_models: Vec<RideModelOption>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Rides/Removed")]
pub struct RideRemovedProps {
    id: String,
    removed_at: String,
    revisions: RevisionPage,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct CreateRide {
    park: Option<String>,
    name: Option<String>,
    category: Option<String>,
    area: Option<String>,
    manufacturer: Option<String>,
    ride_model: Option<String>,
    relocated_from: Option<String>,
    status: Option<Value>,
    began: Option<Value>,
    min_height_cm: Option<Value>,
    max_height_cm: Option<Value>,
    coaster: Sometimes<Option<Value>>,
    name_history: Sometimes<Option<Value>>,
    status_history: Sometimes<Option<Value>>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeDetails {
    park: Sometimes<Option<String>>,
    category: Sometimes<Option<String>>,
    area: Sometimes<Option<String>>,
    manufacturer: Sometimes<Option<String>>,
    ride_model: Sometimes<Option<String>>,
    relocated_from: Sometimes<Option<String>>,
    min_height_cm: Sometimes<Option<Value>>,
    max_height_cm: Sometimes<Option<Value>>,
    coaster: Sometimes<Option<Value>>,
    version: String,
}

pub(super) async fn manufacturer_choices() -> laravel::Result<Vec<ManufacturerRefResource>> {
    Ok(Manufacturer::query()
        .order_by(Manufacturer::name)
        .order_by(Manufacturer::id)
        .get()
        .await?
        .into_iter()
        .map(ManufacturerRefResource::from)
        .collect())
}

pub async fn new_ride(Params(path): Params<ParkSlugPath>) -> laravel::Result<Page> {
    let Some(park_id) = parse_park_id(&path.park) else {
        return Ok(not_found::show().await);
    };
    let Some(park) = Park::find(park_id).await? else {
        return Ok(not_found::show().await);
    };
    let areas = load_park_areas(park_id).await?;
    head::merge(Head::new().title(format!("New Ride · {}", park.name)));
    Ok(typegen::render(RideNewProps {
        park: RideParkResource {
            id: park.id.to_string(),
            name: park.name,
        },
        areas,
        manufacturers: manufacturer_choices().await?,
        ride_models: list_options().await?,
    }))
}

pub async fn show(Params(path): Params<RidePath>, auth: Auth<User>) -> laravel::Result<Page> {
    let Ok(id) = Uuid::parse_str(&path.ride) else {
        return Ok(not_found::show().await);
    };
    let current = current_ride(id).await?;
    let removed_at = if current.is_none() {
        record_removed_at(RecordType::Ride, id).await?
    } else {
        None
    };
    if current.is_none() && removed_at.is_none() {
        return Ok(not_found::show().await);
    }
    let revisions = list_revisions(
        RevisionScope::Record(RecordType::Ride, id),
        None,
        DEFAULT_LIMIT,
    )
    .await?;
    if let Some(removed_at) = removed_at {
        head::merge(Head::new().title("Ride removed"));
        return Ok(typegen::render(RideRemovedProps {
            id: id.to_string(),
            removed_at,
            revisions,
        })
        .with_status(410));
    }
    let Some((ride, version)) = current else {
        return Ok(not_found::show().await);
    };
    let park_id = Uuid::parse_str(&ride.park.id).map_err(|_| laravel::abort(404))?;
    let areas = load_park_areas(park_id).await?;
    let user = auth.user().await?;
    let (manufacturers, ride_models) = if user.as_ref().is_some_and(User::has_completed_onboarding)
    {
        (manufacturer_choices().await?, list_options().await?)
    } else {
        (Vec::new(), Vec::new())
    };
    let pending_revisions = if let Some(user) = user {
        Revision::query()
            .filter(Revision::record_type.eq(RecordType::Ride))
            .filter(Revision::record_id.eq(id))
            .filter(Revision::contributor_id.eq(user.id))
            .filter(Revision::state.eq(RevisionState::Pending))
            .count()
            .await?
    } else {
        0
    };
    head::merge(Head::new().title(ride.name.clone()));
    let (browse_park, browse_parks) = browse_park(park_id)
        .await
        .map(|(park, page)| (Some(park), Some(page)))
        .map_err(laravel::report)
        .unwrap_or_default();
    let browse_rides = browse_rides(park_id, None)
        .await
        .map_err(laravel::report)
        .ok();
    Ok(typegen::render(RideShowProps {
        ride,
        browse_park,
        browse_parks,
        browse_rides,
        areas,
        manufacturers,
        ride_models,
        version: version.to_string(),
        revisions,
        pending_revisions,
    }))
}

#[laravel::http::middleware]
pub async fn require_ride_contributor(
    auth: Auth<User>,
    request: Request,
    next: laravel::http::Next,
) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        let path = if request.path() == "/rides" {
            "/parks"
        } else if request.path().ends_with("/rides/new") {
            request.path()
        } else {
            request
                .path()
                .rsplit_once('/')
                .map_or("/parks", |(path, _)| path)
        };
        return Ok(Redirect::to(url::route(sign_in_page, [("redirect", path)])?).into_response());
    };
    if request.path().ends_with("/rides/new")
        && user.needs_terms()
        && !request.session()?.has("errors")
    {
        let return_to = request
            .uri()
            .path_and_query()
            .map_or("/parks", |path| path.as_str());
        return Ok(
            Redirect::to(url::route(accept_terms_page, [("redirect", return_to)])?).into_response(),
        );
    }
    Ok(next.run(request).await)
}

pub(super) fn parse_optional_uuid(
    value: Option<String>,
    field: &str,
    label: &str,
) -> laravel::Result<Option<Uuid>> {
    match value.as_deref() {
        None | Some("") => Ok(None),
        Some(raw) => match Uuid::parse_str(raw) {
            Ok(id) => Ok(Some(id)),
            Err(_) => invalid!(field.to_owned() => format!("Choose a valid {label}.")),
        },
    }
}

fn parse_relocated_from(value: Option<String>) -> laravel::Result<Option<Uuid>> {
    let value = value.map(|value| {
        let value = value.trim();
        if let Ok(uri) = value.parse::<laravel::axum::http::Uri>()
            && let Some(id) = uri.path().trim_end_matches('/').strip_prefix("/rides/")
        {
            return id.to_owned();
        }
        value.to_owned()
    });
    parse_optional_uuid(value, "relocated_from", "Ride")
}

fn parse_category(value: Option<String>) -> laravel::Result<Category> {
    match value.as_deref() {
        None | Some("") => invalid!(category => "Choose a Category."),
        Some(raw) => match Category::parse(raw) {
            Some(category) => Ok(category),
            None => invalid!(category => "Choose a valid Category."),
        },
    }
}

pub(super) fn parse_height(value: Option<Value>, field: &str) -> laravel::Result<Option<i32>> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                match trimmed.parse::<i32>() {
                    Ok(height) if height > 0 => Ok(Some(height)),
                    _ => {
                        invalid!(field.to_owned() => "Enter a whole number of centimetres above 0.")
                    }
                }
            }
        }
        Some(Value::Number(number)) => match number.as_i64().and_then(|n| i32::try_from(n).ok()) {
            Some(height) if height > 0 => Ok(Some(height)),
            _ => invalid!(field.to_owned() => "Enter a whole number of centimetres above 0."),
        },
        _ => invalid!(field.to_owned() => "Enter a whole number of centimetres above 0."),
    }
}

pub(super) fn parse_coaster(
    input: Sometimes<Option<Value>>,
) -> laravel::Result<Option<CoasterStats>> {
    // See ADR 0005.
    let Sometimes::Present(value) = input else {
        return Ok(None);
    };
    let mut fields = match value {
        Some(Value::Object(fields)) => fields,
        Some(Value::String(text)) => match serde_json::from_str(&text) {
            Ok(fields) => fields,
            Err(_) => invalid!(coaster => "Enter valid coaster stats."),
        },
        Some(Value::Null) | None => return Ok(Some(CoasterStats::default())),
        _ => invalid!(coaster => "Enter valid coaster stats."),
    };
    for (field, value) in &mut fields {
        if let Value::String(text) = value {
            let text = text.trim();
            *value = if text.is_empty() {
                Value::Null
            } else {
                let parsed = match field.as_str() {
                    "launched" => text.parse::<bool>().ok().map(Value::from),
                    "inversions" => text.parse::<i32>().ok().map(Value::from),
                    _ => text
                        .parse::<f64>()
                        .ok()
                        .and_then(serde_json::Number::from_f64)
                        .map(Value::Number),
                };
                match parsed {
                    Some(value) => value,
                    None => invalid!(field.clone() => "Enter a valid value."),
                }
            };
        }
    }
    match CoasterStats::deserialize(Value::Object(fields)) {
        Ok(stats) => Ok(Some(stats)),
        Err(_) => invalid!(coaster => "Enter valid coaster stats."),
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<CreateRide>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let mut raw = park_json(&request);
    let new = NewPlacement::parse(form.park, form.area)?;
    let manufacturer_id = parse_optional_uuid(form.manufacturer, "manufacturer", "Manufacturer")?;
    let ride_model_id = parse_optional_uuid(form.ride_model, "ride_model", "Ride Model")?;
    let relocated_from = parse_relocated_from(form.relocated_from)?;
    let category = parse_category(form.category)?;
    let placement = new.with_histories(
        RecordType::Ride,
        &mut raw,
        form.name,
        form.name_history,
        form.status,
        form.began,
        form.status_history,
    )?;
    let min_height_cm = parse_height(form.min_height_cm, "min_height_cm")?;
    let max_height_cm = parse_height(form.max_height_cm, "max_height_cm")?;
    let fields = NewRide {
        manufacturer_id,
        ride_model_id,
        relocated_from,
        category,
        min_height_cm,
        max_height_cm,
        coaster: parse_coaster(form.coaster)?,
    };
    let edit = RideSave::Create(placement, fields);
    let Some(ride) = saved(save(None, user.id, edit).await?)? else {
        return Ok(Redirect::to("/settings?created=ride#your-revisions"));
    };
    Ok(Redirect::to(format!("/rides/{}", ride.id)))
}

pub async fn change_name(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RidePath>,
    Valid(form): Valid<ChangeName>,
) -> laravel::Result<Redirect> {
    let edit = RideSave::History(form.edit(RecordType::Ride)?);
    update(user.id, path, &form.version, edit).await
}

pub async fn change_status(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RidePath>,
    Valid(form): Valid<ChangeStatus>,
) -> laravel::Result<Redirect> {
    let edit = RideSave::History(form.edit()?);
    update(user.id, path, &form.version, edit).await
}

pub async fn change_details(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RidePath>,
    Valid(form): Valid<ChangeDetails>,
) -> laravel::Result<Redirect> {
    // See ADR 0004: Park and Category cannot change on an existing Ride.
    let park_id = park_change(RecordType::Ride, form.park)?;
    let category = match form.category {
        Sometimes::Missing => None,
        Sometimes::Present(value) => Some(parse_category(value)?),
    };
    let area_id = area_change(form.area)?;
    let manufacturer_id = match form.manufacturer {
        Sometimes::Missing => None,
        Sometimes::Present(value) => {
            Some(parse_optional_uuid(value, "manufacturer", "Manufacturer")?)
        }
    };
    let ride_model_id = match form.ride_model {
        Sometimes::Missing => None,
        Sometimes::Present(value) => Some(parse_optional_uuid(value, "ride_model", "Ride Model")?),
    };
    let relocated_from = match form.relocated_from {
        Sometimes::Missing => None,
        Sometimes::Present(value) => Some(parse_relocated_from(value)?),
    };
    let min_height_cm = match form.min_height_cm {
        Sometimes::Missing => None,
        Sometimes::Present(value) => Some(parse_height(value, "min_height_cm")?),
    };
    let max_height_cm = match form.max_height_cm {
        Sometimes::Missing => None,
        Sometimes::Present(value) => Some(parse_height(value, "max_height_cm")?),
    };
    update(
        user.id,
        path,
        &form.version,
        RideSave::Details {
            park_id,
            area_id,
            fields: RideDetailsChange {
                category,
                manufacturer_id,
                ride_model_id,
                relocated_from,
                min_height_cm,
                max_height_cm,
                coaster: parse_coaster(form.coaster)?,
            },
        },
    )
    .await
}

pub async fn change_name_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RidePath>,
    form: ValidRequest<ChangeNameHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let edit = RideSave::History(form.edit(&request)?);
    update(user.id, path, &form.version, edit).await
}

pub async fn change_status_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RidePath>,
    form: ValidRequest<ChangeStatusHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let edit = RideSave::History(form.edit(&request)?);
    update(user.id, path, &form.version, edit).await
}

async fn update(
    user: i64,
    path: RidePath,
    version: &str,
    edit: RideSave,
) -> laravel::Result<Redirect> {
    let id = Uuid::parse_str(&path.ride).map_err(|_| laravel::abort(404))?;
    let Ok(version) = version.parse() else {
        invalid!(save => "Reload the page before saving.")
    };
    saved(save(Some((id, version)), user, edit).await?)?;
    Ok(Redirect::to(format!("/rides/{id}")))
}

fn saved(result: RideSaveResult) -> laravel::Result<Option<Ride>> {
    use RideRefusal::*;
    placed::saved(RecordType::Ride, result, |refusal| match refusal {
        UnknownManufacturer => invalid!(manufacturer => "Choose an existing Manufacturer."),
        UnknownRideModel => invalid!(ride_model => "Choose an existing Ride Model."),
        RideModelManufacturerMismatch => {
            invalid!(ride_model => "Choose a Ride Model belonging to this Ride’s Manufacturer.")
        }
        CategoryImmutable => {
            invalid!(category => "A Ride’s Category cannot be changed. A new Category is a new Ride.")
        }
        InvalidMinHeight => {
            invalid!(min_height_cm => "Enter a whole number of centimetres above 0.")
        }
        InvalidMaxHeight => {
            invalid!(max_height_cm => "Enter a whole number of centimetres above 0.")
        }
        HeightRangeInverted => {
            invalid!(max_height_cm => "Maximum height must be at least the minimum height.")
        }
    })
}
