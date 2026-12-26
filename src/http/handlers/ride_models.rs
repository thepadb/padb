//! Web pages and form handlers for Ride Models. See ADR 0025.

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
use crate::http::resources::ride::{BrowseRide, list_ride_model_rides};
use crate::http::resources::ride_model::{RideModelResource, current_ride_model, list_ride_models};
use crate::http::resources::{
    DEFAULT_LIMIT, RevisionPage, RevisionScope, list_revisions, record_removed_at,
};
use crate::models::moderation::BANNED;
use crate::models::{
    Category, NameHistoryEntry, PartialDate, RecordType, Revision, RevisionState, RideModel,
    RideModelSave, RideModelSaveResult, RideModelStats, User,
};

use super::accounts::sign_in_page;
use super::not_found;
use super::onboarding::accept_terms_page;
use super::parks::{park_json, parse_entries};
use super::rides::{manufacturer_choices, parse_coaster, parse_height, parse_optional_uuid};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RideModelPath {
    pub ride_model: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("RideModels/Index")]
pub struct RideModelsIndexProps {
    ride_models: Vec<RideModelResource>,
    next: Option<String>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("RideModels/Show")]
pub struct RideModelShowProps {
    ride_model: RideModelResource,
    rides: Vec<BrowseRide>,
    version: String,
    revisions: RevisionPage,
    pending_revisions: u64,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("RideModels/New")]
pub struct RideModelNewProps {
    manufacturers: Vec<ManufacturerRefResource>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("RideModels/Removed")]
pub struct RideModelRemovedProps {
    id: String,
    removed_at: String,
    revisions: RevisionPage,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct CreateRideModel {
    name: Option<String>,
    manufacturer: Option<String>,
    category: Option<String>,
    min_height_cm: Option<Value>,
    max_height_cm: Option<Value>,
    coaster: Sometimes<Option<Value>>,
    name_history: Sometimes<Option<Value>>,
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
pub struct ChangeDetails {
    category: Option<String>,
    min_height_cm: Option<Value>,
    max_height_cm: Option<Value>,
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

pub async fn index() -> laravel::Result<Page> {
    let page = list_ride_models(None, DEFAULT_LIMIT, None).await?;
    head::merge(Head::new().title("Ride Models"));
    Ok(typegen::render(RideModelsIndexProps {
        ride_models: page.ride_models,
        next: page.next,
    }))
}

pub async fn show(Params(path): Params<RideModelPath>, auth: Auth<User>) -> laravel::Result<Page> {
    let Ok(id) = Uuid::parse_str(&path.ride_model) else {
        return Ok(not_found::show().await);
    };
    let current = current_ride_model(id).await?;
    let removed_at = if current.is_none() {
        record_removed_at(RecordType::RideModel, id).await?
    } else {
        None
    };
    if current.is_none() && removed_at.is_none() {
        return Ok(not_found::show().await);
    }
    let revisions = list_revisions(
        RevisionScope::Record(RecordType::RideModel, id),
        None,
        DEFAULT_LIMIT,
    )
    .await?;
    if let Some(removed_at) = removed_at {
        head::merge(Head::new().title("Ride Model removed"));
        return Ok(typegen::render(RideModelRemovedProps {
            id: id.to_string(),
            removed_at,
            revisions,
        })
        .with_status(410));
    }
    let Some((ride_model, version)) = current else {
        return Ok(not_found::show().await);
    };
    let pending_revisions = if let Some(user) = auth.user().await? {
        Revision::query()
            .filter(Revision::record_type.eq(RecordType::RideModel))
            .filter(Revision::record_id.eq(id))
            .filter(Revision::contributor_id.eq(user.id))
            .filter(Revision::state.eq(RevisionState::Pending))
            .count()
            .await?
    } else {
        0
    };
    head::merge(Head::new().title(ride_model.details.name.clone()));
    Ok(typegen::render(RideModelShowProps {
        ride_model,
        rides: list_ride_model_rides(id).await?,
        version: version.to_string(),
        revisions,
        pending_revisions,
    }))
}

pub async fn new_ride_model() -> laravel::Result<Page> {
    head::merge(Head::new().title("New Ride Model"));
    Ok(typegen::render(RideModelNewProps {
        manufacturers: manufacturer_choices().await?,
    }))
}

#[laravel::http::middleware]
pub async fn require_ride_model_contributor(
    auth: Auth<User>,
    request: Request,
    next: laravel::http::Next,
) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        let path = if matches!(request.path(), "/ride-models" | "/ride-models/new") {
            "/ride-models/new"
        } else {
            request
                .path()
                .rsplit_once('/')
                .map_or("/ride-models", |(path, _)| path)
        };
        return Ok(Redirect::to(url::route(sign_in_page, [("redirect", path)])?).into_response());
    };
    if request.path() == "/ride-models/new"
        && user.needs_terms()
        && !request.session()?.has("errors")
    {
        let return_to = request
            .uri()
            .path_and_query()
            .map_or("/ride-models/new", |path| path.as_str());
        return Ok(
            Redirect::to(url::route(accept_terms_page, [("redirect", return_to)])?).into_response(),
        );
    }
    Ok(next.run(request).await)
}

fn stats(
    category: Option<String>,
    min: Option<Value>,
    max: Option<Value>,
    coaster: Sometimes<Option<Value>>,
) -> laravel::Result<RideModelStats> {
    let category = match category.as_deref() {
        None | Some("") => None,
        Some(raw) => match Category::parse(raw) {
            Some(category) => Some(category),
            None => invalid!(category => "Choose a valid Category."),
        },
    };
    Ok(RideModelStats {
        category,
        min_height_cm: parse_height(min, "min_height_cm")?,
        max_height_cm: parse_height(max, "max_height_cm")?,
        coaster: parse_coaster(coaster)?,
    })
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<CreateRideModel>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let name = form.name.filter(|name| !name.trim().is_empty());
    let history = park_json(&request)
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
        (None, None) => invalid!(name => "Enter the Ride Model’s name."),
    };
    let Some(manufacturer_id) =
        parse_optional_uuid(form.manufacturer, "manufacturer", "Manufacturer")?
    else {
        invalid!(manufacturer => "Choose a Manufacturer.");
    };
    let edit = RideModelSave::Create {
        names,
        manufacturer_id,
        stats: stats(
            form.category,
            form.min_height_cm,
            form.max_height_cm,
            form.coaster,
        )?,
    };
    let Some(ride_model) = saved(RideModel::save_revision(None, user.id, edit).await?)? else {
        return Ok(Redirect::to("/settings?created=ride_model#your-revisions"));
    };
    Ok(Redirect::to(format!("/ride-models/{}", ride_model.id)))
}

pub async fn change_name(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RideModelPath>,
    Valid(form): Valid<ChangeName>,
) -> laravel::Result<Redirect> {
    let Some(name) = form.name.filter(|name| !name.trim().is_empty()) else {
        invalid!(name => "Enter the Ride Model’s name.");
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
        "rename" => RideModelSave::Rename(entry),
        "correct" => RideModelSave::CorrectName(entry),
        _ => invalid!(save => "Choose how the name changed."),
    };
    update(user.id, path, &form.version, edit).await
}

pub async fn change_details(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RideModelPath>,
    Valid(form): Valid<ChangeDetails>,
) -> laravel::Result<Redirect> {
    update(
        user.id,
        path,
        &form.version,
        RideModelSave::Details(stats(
            form.category,
            form.min_height_cm,
            form.max_height_cm,
            form.coaster,
        )?),
    )
    .await
}

pub async fn change_name_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<RideModelPath>,
    form: ValidRequest<ChangeNameHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("name_history")
        .unwrap_or(form.name_history);
    let names = parse_entries(value, "name_history", "name")?;
    update(
        user.id,
        path,
        &form.version,
        RideModelSave::NameHistory(names),
    )
    .await
}

async fn update(
    user: i64,
    path: RideModelPath,
    version: &str,
    edit: RideModelSave,
) -> laravel::Result<Redirect> {
    let id = Uuid::parse_str(&path.ride_model).map_err(|_| laravel::abort(404))?;
    let Ok(version) = version.parse() else {
        invalid!(save => "Reload the page before saving.")
    };
    saved(RideModel::save_revision(Some((id, version)), user, edit).await?)?;
    Ok(Redirect::to(format!("/ride-models/{id}")))
}

fn saved(result: RideModelSaveResult) -> laravel::Result<Option<RideModel>> {
    use RideModelSaveResult::*;
    match result {
        Saved(ride_model) => Ok(Some(ride_model)),
        Pending => Ok(None),
        UnknownManufacturer => invalid!(manufacturer => "Choose an existing Manufacturer."),
        InvalidHeights => {
            invalid!(max_height_cm => "Maximum height must be at least the minimum height.")
        }
        NotFound => Err(laravel::abort(404)),
        Stale => {
            invalid!(save => "This Ride Model changed while you were editing. Reload the page and try again.")
        }
        Unchanged => invalid!(save => "This save changes nothing."),
        TermsOutdated => {
            invalid!(terms_outdated => "Accept the current contributor terms before saving.", save => "Accept the current contributor terms before saving.")
        }
        Banned => invalid!(save => BANNED),
        NotOnboarded => invalid!(save => "Finish setting up your account before saving."),
        UnsupportedEdit => invalid!(save => "This edit cannot be applied to the Ride Model."),
        EmptyNameHistory => {
            invalid!(name => "A Ride Model needs at least one Name History entry.")
        }
        BlankName(index) => {
            invalid!(name => "Enter the Ride Model’s name.", format!("name_history[{index}].name") => "Enter the Ride Model’s name.")
        }
    }
}
