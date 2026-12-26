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
use serde_json::{Value, json};

use crate::http::resources::manufacturer::ManufacturerRefResource;
use crate::http::resources::ride::{
    BrowseRidePage, RideParkResource, RideResource, browse_rides, current_ride,
};
use crate::http::resources::ride_model::{RideModelOption, list_options};
use crate::http::resources::{
    AreaResource, DEFAULT_LIMIT, RevisionPage, RevisionScope, list_revisions, record_removed_at,
};
use crate::models::moderation::BANNED;
use crate::models::{
    Area, Category, CoasterStats, Manufacturer, NameHistoryEntry, Park, PartialDate, RecordType,
    Revision, RevisionState, Ride, RideSave, RideSaveResult, User,
};

use super::accounts::sign_in_page;
use super::not_found;
use super::onboarding::accept_terms_page;
use super::parks::{ParkSlugPath, park_json, parse_entries, parse_park_id, status_entries};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RidePath {
    pub ride: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Rides/Show")]
pub struct RideShowProps {
    ride: RideResource,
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
pub struct ChangeName {
    name: Option<String>,
    operation: String,
    first_used: Option<String>,
    version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeStatus {
    status: Option<Value>,
    began: Option<Value>,
    operation: String,
    version: String,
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

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeNameHistory {
    name_history: Value,
    version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeStatusHistory {
    status_history: Value,
    version: String,
}

async fn load_park_areas(park_id: Uuid) -> laravel::Result<Vec<AreaResource>> {
    Ok(Area::query()
        .filter(Area::park_id.eq(park_id))
        .order_by(Area::name)
        .order_by(Area::id)
        .get()
        .await?
        .into_iter()
        .map(|area| AreaResource {
            id: area.id.to_string(),
            name: area.name,
        })
        .collect())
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
    let browse_rides = browse_rides(park_id, None)
        .await
        .map_err(laravel::report)
        .ok();
    Ok(typegen::render(RideShowProps {
        ride,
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
    let Some(park_id) = parse_optional_uuid(form.park, "park", "Park")? else {
        invalid!(park => "Choose a Park.");
    };
    let area_id = parse_optional_uuid(form.area, "area", "Area")?;
    let manufacturer_id = parse_optional_uuid(form.manufacturer, "manufacturer", "Manufacturer")?;
    let ride_model_id = parse_optional_uuid(form.ride_model, "ride_model", "Ride Model")?;
    let relocated_from = parse_relocated_from(form.relocated_from)?;
    let category = parse_category(form.category)?;
    let name = form.name.filter(|name| !name.trim().is_empty());
    let history = raw
        .remove("name_history")
        .or_else(|| match form.name_history {
            Sometimes::Missing => None,
            Sometimes::Present(value) => Some(value.unwrap_or_default()),
        });
    let names = match (name, history) {
        (Some(_), Some(_)) => invalid!(name => "Send either a name or a Name History."),
        (Some(name), None) => vec![NameHistoryEntry {
            name,
            first_used: None,
        }],
        (None, Some(history)) => parse_entries(history, "name_history", "name")?,
        (None, None) => invalid!(name => "Enter the Ride’s name."),
    };
    let statuses = match (
        form.status,
        form.began,
        raw.remove("status_history")
            .or_else(|| match form.status_history {
                Sometimes::Missing => None,
                Sometimes::Present(value) => Some(value.unwrap_or_default()),
            }),
    ) {
        (Some(_), _, Some(_)) | (_, Some(_), Some(_)) => {
            invalid!(status => "Send either a Status or a Status History.")
        }
        (None, Some(_), None) => invalid!(status => "Choose a Status before adding a date."),
        (Some(status), began, None) => {
            status_entries(json!([{ "status": status, "began": began }]))?
        }
        (None, None, Some(history)) => status_entries(history)?,
        (None, None, None) => Vec::new(),
    };
    let min_height_cm = parse_height(form.min_height_cm, "min_height_cm")?;
    let max_height_cm = parse_height(form.max_height_cm, "max_height_cm")?;
    let edit = RideSave::Create {
        park_id,
        area_id,
        manufacturer_id,
        ride_model_id,
        relocated_from,
        category,
        names,
        statuses,
        min_height_cm,
        max_height_cm,
        coaster: parse_coaster(form.coaster)?,
    };
    let Some(ride) = saved(Ride::save_revision(None, user.id, edit).await?)? else {
        return Ok(Redirect::to("/settings?created=ride#your-revisions"));
    };
    Ok(Redirect::to(format!("/rides/{}", ride.id)))
}

pub async fn change_name(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RidePath>,
    Valid(form): Valid<ChangeName>,
) -> laravel::Result<Redirect> {
    let Some(name) = form.name.filter(|name| !name.trim().is_empty()) else {
        invalid!(name => "Enter the Ride’s name.");
    };
    let first_used = match form.first_used.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => match PartialDate::parse(value) {
            Some(date) => Some(date),
            None => invalid!(first_used => "Enter a year, a month and year, or a full date."),
        },
        None => None,
    };
    let entry = NameHistoryEntry { name, first_used };
    let edit = match form.operation.as_str() {
        "rename" => RideSave::Rename(entry),
        "correct" => RideSave::CorrectName(entry),
        _ => invalid!(save => "Choose how the name changed."),
    };
    update(user.id, path, &form.version, edit).await
}

pub async fn change_status(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RidePath>,
    Valid(form): Valid<ChangeStatus>,
) -> laravel::Result<Redirect> {
    let mut entries = status_entries(json!([{ "status": form.status, "began": form.began }]))?;
    let entry = entries.remove(0);
    let edit = match form.operation.as_str() {
        "add" => RideSave::AddStatus(entry),
        "fix" => RideSave::CorrectStatus(entry),
        _ => invalid!(save => "Choose how the Status changed."),
    };
    update(user.id, path, &form.version, edit).await
}

pub async fn change_details(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RidePath>,
    Valid(form): Valid<ChangeDetails>,
) -> laravel::Result<Redirect> {
    // See ADR 0004: Park and Category cannot change on an existing Ride.
    let park_id = match form.park {
        Sometimes::Missing => None,
        Sometimes::Present(value) => match parse_optional_uuid(value, "park", "Park")? {
            Some(id) => Some(id),
            None => invalid!(park => "A Ride’s Park cannot be changed."),
        },
    };
    let category = match form.category {
        Sometimes::Missing => None,
        Sometimes::Present(value) => Some(parse_category(value)?),
    };
    let area_id = match form.area {
        Sometimes::Missing => None,
        Sometimes::Present(value) => Some(parse_optional_uuid(value, "area", "Area")?),
    };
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
            category,
            area_id,
            manufacturer_id,
            ride_model_id,
            relocated_from,
            min_height_cm,
            max_height_cm,
            coaster: parse_coaster(form.coaster)?,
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
    let value = park_json(&request)
        .remove("name_history")
        .unwrap_or(form.name_history);
    let names = parse_entries(value, "name_history", "name")?;
    update(user.id, path, &form.version, RideSave::NameHistory(names)).await
}

pub async fn change_status_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RidePath>,
    form: ValidRequest<ChangeStatusHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("status_history")
        .unwrap_or(form.status_history);
    let statuses = status_entries(value)?;
    update(
        user.id,
        path,
        &form.version,
        RideSave::StatusHistory(statuses),
    )
    .await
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
    saved(Ride::save_revision(Some((id, version)), user, edit).await?)?;
    Ok(Redirect::to(format!("/rides/{id}")))
}

fn saved(result: RideSaveResult) -> laravel::Result<Option<Ride>> {
    use RideSaveResult::*;
    match result {
        Saved(ride) => Ok(Some(ride)),
        Pending => Ok(None),
        NotFound => Err(laravel::abort(404)),
        Stale => {
            invalid!(save => "This Ride changed while you were editing. Reload the page and try again.")
        }
        Unchanged => invalid!(save => "This save changes nothing."),
        TermsOutdated => {
            invalid!(terms_outdated => "Accept the current contributor terms before saving.", save => "Accept the current contributor terms before saving.")
        }
        Banned => invalid!(save => BANNED),
        NotOnboarded => invalid!(save => "Finish setting up your account before saving."),
        UnsupportedEdit => invalid!(save => "This edit cannot be applied to the Ride."),
        EmptyNameHistory => invalid!(name => "A Ride needs at least one Name History entry."),
        BlankName(index) => {
            invalid!(name => "Enter the Ride’s name.", format!("name_history[{index}].name") => "Enter the Ride’s name.")
        }
        EmptyStatusHistory => invalid!(status => "This Ride has no Status yet."),
        UnknownPark => invalid!(park => "Choose an existing Park."),
        InvalidArea => invalid!(area => "Choose one of this Park’s Areas."),
        UnknownManufacturer => invalid!(manufacturer => "Choose an existing Manufacturer."),
        UnknownRideModel => invalid!(ride_model => "Choose an existing Ride Model."),
        RideModelManufacturerMismatch => {
            invalid!(ride_model => "Choose a Ride Model belonging to this Ride’s Manufacturer.")
        }
        ParkImmutable => {
            invalid!(park => "A Ride’s Park cannot be changed. Record a Relocation as a new Ride.")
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
    }
}
