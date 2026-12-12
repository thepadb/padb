//! Web page handlers for Parks list and single Park pages. See ADR 0025, ADR 0026.

use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::str::Uuid;
use laravel::url;
use laravel::validation::invalid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::handlers::not_found;
use crate::http::resources::{
    DEFAULT_LIMIT, ParkResource, RevisionPage, list_park_revisions, list_parks, load_park_resources,
};
use crate::models::{Country, Park, ParkSave, ParkSaveResult, PartialDate, User};

use super::accounts::sign_in_page;

#[laravel::query]
pub struct ParksIndexQuery {
    pub country: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ParkSlugPath {
    pub park: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Parks/Index")]
pub struct ParksIndexProps {
    pub parks: Vec<ParkResource>,
    pub next: Option<String>,
    pub country: Option<String>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Parks/Show")]
pub struct ParkShowProps {
    pub park: ParkResource,
    pub version: String,
    pub revisions: RevisionPage,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Parks/New")]
pub struct ParkNewProps {}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct CreatePark {
    name: Option<String>,
    country: Option<String>,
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

/// Extracts the UUIDv7 from `<uuid>` or `<uuid>-<slug>`.
fn parse_park_id(param: &str) -> Option<Uuid> {
    let prefix = if param.len() == 36 {
        param
    } else if param.len() > 36 && param.as_bytes().get(36) == Some(&b'-') {
        param.get(..36)?
    } else {
        return None;
    };
    Uuid::parse_str(prefix).ok()
}

pub async fn index(Query(query): Query<ParksIndexQuery>) -> laravel::Result<Page> {
    let country = query.country.and_then(|code| Country::try_from(code).ok());
    let page = list_parks(None, DEFAULT_LIMIT, country.as_ref()).await?;
    head::merge(Head::new().title("Parks"));
    Ok(typegen::render(ParksIndexProps {
        parks: page.parks,
        next: page.next,
        country: country.map(|c| c.to_string()),
    }))
}

pub async fn show(Params(path): Params<ParkSlugPath>) -> laravel::Result<Page> {
    let Some(id) = parse_park_id(&path.park) else {
        return Ok(not_found::show().await);
    };
    let Some(record) = Park::find(id).await? else {
        return Ok(not_found::show().await);
    };
    let version = record.version.to_string();
    let park = load_park_resources(vec![record])
        .await?
        .pop()
        .expect("one Park");
    let revisions = list_park_revisions(id, &park.name, None, DEFAULT_LIMIT).await?;
    head::merge(Head::new().title(park.name.clone()));
    Ok(typegen::render(ParkShowProps {
        park,
        version,
        revisions,
    }))
}

pub async fn new_park() -> Page {
    head::merge(Head::new().title("New Park"));
    typegen::render(ParkNewProps {})
}

#[laravel::http::middleware]
pub async fn require_park_contributor(
    auth: Auth<User>,
    request: Request,
    next: laravel::http::Next,
) -> laravel::Result<Response> {
    if auth.user().await?.is_none() {
        let path = if matches!(request.path(), "/parks" | "/parks/new") {
            "/parks/new"
        } else {
            request
                .path()
                .rsplit_once('/')
                .map_or("/parks", |(path, _)| path)
        };
        return Ok(Redirect::to(url::route(sign_in_page, [("redirect", path)])?).into_response());
    }
    Ok(next.run(request).await)
}

fn name_field(value: Option<String>) -> Option<String> {
    value.filter(|name| !name.trim().is_empty())
}

fn country_field(value: Option<String>) -> Option<Country> {
    value.and_then(|value| Country::try_from(value).ok())
}

pub async fn store(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Valid(form): Valid<CreatePark>,
) -> laravel::Result<Redirect> {
    let (name, country) = match (name_field(form.name), country_field(form.country)) {
        (Some(name), Some(country)) => (name, country),
        (None, None) => {
            invalid!(name => "Enter the Park’s name.", country => "Choose the Park’s country.")
        }
        (None, _) => invalid!(name => "Enter the Park’s name."),
        (_, None) => invalid!(country => "Choose the Park’s country."),
    };
    let park =
        saved(Park::save_revision(None, user.id, ParkSave::Create { name, country }).await?)?;
    let slug = park
        .name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase();
    let param = if slug.is_empty() {
        park.id.to_string()
    } else {
        format!("{}-{slug}", park.id)
    };
    Ok(Redirect::to(format!("/parks/{param}")))
}

pub async fn change_name(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<ParkSlugPath>,
    Valid(form): Valid<ChangeName>,
) -> laravel::Result<Redirect> {
    let Some(name) = name_field(form.name) else {
        invalid!(name => "Enter the Park’s name.");
    };
    let first_used = match form.first_used.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => match PartialDate::parse(value) {
            Some(date) => Some(date),
            None => invalid!(first_used => "Enter a year, a month and year, or a full date."),
        },
        None => None,
    };
    let edit = match form.operation.as_str() {
        "rename" => ParkSave::Rename { name, first_used },
        "correct" => ParkSave::CorrectName { name, first_used },
        _ => invalid!(save => "Choose how the name changed."),
    };
    edit_park(user.id, &path.park, &form.version, edit).await
}

pub async fn change_country(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<ParkSlugPath>,
    Valid(form): Valid<ChangeCountry>,
) -> laravel::Result<Redirect> {
    let Some(country) = country_field(form.country) else {
        invalid!(country => "Choose the Park’s country.");
    };
    edit_park(
        user.id,
        &path.park,
        &form.version,
        ParkSave::ChangeCountry(country),
    )
    .await
}

async fn edit_park(
    user: i64,
    path: &str,
    version: &str,
    edit: ParkSave,
) -> laravel::Result<Redirect> {
    let Some(id) = parse_park_id(path) else {
        return Err(laravel::abort(404));
    };
    let Ok(version) = version.parse() else {
        invalid!(save => "Reload the page before saving.");
    };
    saved(Park::save_revision(Some((id, version)), user, edit).await?)?;
    Ok(Redirect::to(format!("/parks/{path}")))
}

fn saved(result: ParkSaveResult) -> laravel::Result<Park> {
    match result {
        ParkSaveResult::Saved(park) => Ok(park),
        ParkSaveResult::NotFound => Err(laravel::abort(404)),
        ParkSaveResult::Stale => {
            invalid!(save => "This Park changed while you were editing. Reload the page and try again.")
        }
        ParkSaveResult::Unchanged => invalid!(save => "This save changes nothing."),
        ParkSaveResult::Refused => {
            invalid!(save => "Accept the current contributor terms before saving.")
        }
    }
}
