//! Web pages and form handlers for Manufacturers. See ADR 0025.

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

use crate::http::resources::manufacturer::{
    ManufacturerResource, current_manufacturer, list_manufacturers,
};
use crate::http::resources::ride::{BrowseRide, list_manufacturer_rides};
use crate::http::resources::ride_model::{RideModelRefResource, list_manufacturer_ride_models};
use crate::http::resources::{
    DEFAULT_LIMIT, RevisionPage, RevisionScope, list_revisions, record_removed_at,
};
use crate::models::moderation::BANNED;
use crate::models::{
    Country, Manufacturer, ManufacturerSave, ManufacturerSaveResult, NameHistoryEntry, PartialDate,
    RecordType, Revision, RevisionState, User,
};

use super::accounts::sign_in_page;
use super::not_found;
use super::onboarding::accept_terms_page;
use super::parks::{park_json, parse_entries};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManufacturerPath {
    pub manufacturer: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Manufacturers/Index")]
pub struct ManufacturersIndexProps {
    manufacturers: Vec<ManufacturerResource>,
    next: Option<String>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Manufacturers/Show")]
pub struct ManufacturerShowProps {
    manufacturer: ManufacturerResource,
    rides: Vec<BrowseRide>,
    ride_models: Vec<RideModelRefResource>,
    version: String,
    revisions: RevisionPage,
    pending_revisions: u64,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Manufacturers/New")]
pub struct ManufacturerNewProps {}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Manufacturers/Removed")]
pub struct ManufacturerRemovedProps {
    id: String,
    removed_at: String,
    revisions: RevisionPage,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct CreateManufacturer {
    name: Option<String>,
    country: Option<String>,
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
pub struct ChangeCountry {
    country: Option<String>,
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
    let page = list_manufacturers(None, DEFAULT_LIMIT).await?;
    head::merge(Head::new().title("Manufacturers"));
    Ok(typegen::render(ManufacturersIndexProps {
        manufacturers: page.manufacturers,
        next: page.next,
    }))
}

pub async fn show(
    Params(path): Params<ManufacturerPath>,
    auth: Auth<User>,
) -> laravel::Result<Page> {
    let Ok(id) = Uuid::parse_str(&path.manufacturer) else {
        return Ok(not_found::show().await);
    };
    let current = current_manufacturer(id).await?;
    let removed_at = if current.is_none() {
        record_removed_at(RecordType::Manufacturer, id).await?
    } else {
        None
    };
    if current.is_none() && removed_at.is_none() {
        return Ok(not_found::show().await);
    }
    let revisions = list_revisions(
        RevisionScope::Record(RecordType::Manufacturer, id),
        None,
        DEFAULT_LIMIT,
    )
    .await?;
    if let Some(removed_at) = removed_at {
        head::merge(Head::new().title("Manufacturer removed"));
        return Ok(typegen::render(ManufacturerRemovedProps {
            id: id.to_string(),
            removed_at,
            revisions,
        })
        .with_status(410));
    }
    let Some((manufacturer, version)) = current else {
        return Ok(not_found::show().await);
    };
    let pending_revisions = if let Some(user) = auth.user().await? {
        Revision::query()
            .filter(Revision::record_type.eq(RecordType::Manufacturer))
            .filter(Revision::record_id.eq(id))
            .filter(Revision::contributor_id.eq(user.id))
            .filter(Revision::state.eq(RevisionState::Pending))
            .count()
            .await?
    } else {
        0
    };
    head::merge(Head::new().title(manufacturer.name.clone()));
    Ok(typegen::render(ManufacturerShowProps {
        manufacturer,
        rides: list_manufacturer_rides(id).await?,
        ride_models: list_manufacturer_ride_models(id).await?,
        version: version.to_string(),
        revisions,
        pending_revisions,
    }))
}

pub async fn new_manufacturer() -> Page {
    head::merge(Head::new().title("New Manufacturer"));
    typegen::render(ManufacturerNewProps {})
}

#[laravel::http::middleware]
pub async fn require_manufacturer_contributor(
    auth: Auth<User>,
    request: Request,
    next: laravel::http::Next,
) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        let path = if matches!(request.path(), "/manufacturers" | "/manufacturers/new") {
            "/manufacturers/new"
        } else {
            request
                .path()
                .rsplit_once('/')
                .map_or("/manufacturers", |(path, _)| path)
        };
        return Ok(Redirect::to(url::route(sign_in_page, [("redirect", path)])?).into_response());
    };
    if request.path() == "/manufacturers/new"
        && user.needs_terms()
        && !request.session()?.has("errors")
    {
        let return_to = request
            .uri()
            .path_and_query()
            .map_or("/manufacturers/new", |path| path.as_str());
        return Ok(
            Redirect::to(url::route(accept_terms_page, [("redirect", return_to)])?).into_response(),
        );
    }
    Ok(next.run(request).await)
}

fn country(value: Option<String>) -> laravel::Result<Option<Country>> {
    match value.as_deref() {
        None | Some("") => Ok(None),
        Some(value) => match Country::try_from(value.to_owned()) {
            Ok(country) => Ok(Some(country)),
            Err(_) => invalid!(country => "Choose a country or leave it blank."),
        },
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<CreateManufacturer>,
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
        (None, None) => invalid!(name => "Enter the Manufacturer’s name."),
    };
    let edit = ManufacturerSave::Create {
        names,
        country: country(form.country)?,
    };
    let Some(manufacturer) = saved(Manufacturer::save_revision(None, user.id, edit).await?)? else {
        return Ok(Redirect::to(
            "/settings?created=manufacturer#your-revisions",
        ));
    };
    Ok(Redirect::to(format!("/manufacturers/{}", manufacturer.id)))
}

pub async fn change_name(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ManufacturerPath>,
    Valid(form): Valid<ChangeName>,
) -> laravel::Result<Redirect> {
    let Some(name) = form.name.filter(|name| !name.trim().is_empty()) else {
        invalid!(name => "Enter the Manufacturer’s name.");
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
        "rename" => ManufacturerSave::Rename(entry),
        "correct" => ManufacturerSave::CorrectName(entry),
        _ => invalid!(save => "Choose how the name changed."),
    };
    update(user.id, path, &form.version, edit).await
}

pub async fn change_country(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ManufacturerPath>,
    Valid(form): Valid<ChangeCountry>,
) -> laravel::Result<Redirect> {
    update(
        user.id,
        path,
        &form.version,
        ManufacturerSave::Country(country(form.country)?),
    )
    .await
}

pub async fn change_name_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ManufacturerPath>,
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
        ManufacturerSave::NameHistory(names),
    )
    .await
}

async fn update(
    user: i64,
    path: ManufacturerPath,
    version: &str,
    edit: ManufacturerSave,
) -> laravel::Result<Redirect> {
    let id = Uuid::parse_str(&path.manufacturer).map_err(|_| laravel::abort(404))?;
    let Ok(version) = version.parse() else {
        invalid!(save => "Reload the page before saving.")
    };
    saved(Manufacturer::save_revision(Some((id, version)), user, edit).await?)?;
    Ok(Redirect::to(format!("/manufacturers/{id}")))
}

fn saved(result: ManufacturerSaveResult) -> laravel::Result<Option<Manufacturer>> {
    use ManufacturerSaveResult::*;
    match result {
        Saved(manufacturer) => Ok(Some(manufacturer)),
        Pending => Ok(None),
        NotFound => Err(laravel::abort(404)),
        Stale => {
            invalid!(save => "This Manufacturer changed while you were editing. Reload the page and try again.")
        }
        Unchanged => invalid!(save => "This save changes nothing."),
        TermsOutdated => {
            invalid!(terms_outdated => "Accept the current contributor terms before saving.", save => "Accept the current contributor terms before saving.")
        }
        Banned => invalid!(save => BANNED),
        NotOnboarded => invalid!(save => "Finish setting up your account before saving."),
        UnsupportedEdit => invalid!(save => "This edit cannot be applied to the Manufacturer."),
        EmptyNameHistory => {
            invalid!(name => "A Manufacturer needs at least one Name History entry.")
        }
        BlankName(index) => {
            invalid!(name => "Enter the Manufacturer’s name.", format!("name_history[{index}].name") => "Enter the Manufacturer’s name.")
        }
    }
}
