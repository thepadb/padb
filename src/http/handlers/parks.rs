//! Web page handlers for Parks list and single Park pages. See ADR 0025, ADR 0026.

use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::str::Uuid;
use laravel::url;
use laravel::validation::{InvalidInput, Sometimes, ValidRequest, invalid};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::http::handlers::not_found;
use crate::http::handlers::operators::operator_choices;
use crate::http::resources::destination::{BrowseContext, browse_park};
use crate::http::resources::event::{EventSummaryResource, list_park_events};
use crate::http::resources::meet_and_greet::{
    MeetAndGreetSummaryResource, list_park_meet_and_greets,
};
use crate::http::resources::operator::OperatorRefResource;
use crate::http::resources::park::load_current_park_resource;
use crate::http::resources::restaurant::{RestaurantSummaryResource, list_park_restaurants};
use crate::http::resources::ride::{RideSummaryResource, list_park_rides};
use crate::http::resources::shop::{ShopSummaryResource, list_park_shops};
use crate::http::resources::show::{ShowSummaryResource, list_park_shows};
use crate::http::resources::walk_through::{WalkThroughSummaryResource, list_park_walk_throughs};
use crate::http::resources::{
    DEFAULT_LIMIT, ParkResource, RevisionPage, RevisionScope, list_parks, list_revisions,
    record_removed_at,
};
use crate::models::moderation::BANNED;
use crate::models::{
    AreaSave, Country, InvalidParkSave, NameHistoryEntry, OperatorHistorySave, Park, ParkFields,
    ParkSave, ParkSaveResult, ParkStatus, PartialDate, RecordType, Revision, RevisionState,
    StatusHistoryEntry, User,
};

use super::accounts::sign_in_page;
use super::onboarding::accept_terms_page;
use super::resorts::{ResortLink, resort_choices};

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
    pub resort: Option<ResortLink>,
    pub resorts: Vec<ResortLink>,
    pub browse: Option<BrowseContext>,
    /// The Operators an Operator History may name, for someone who may edit it.
    pub operators: Vec<OperatorRefResource>,
    pub rides: Vec<RideSummaryResource>,
    pub shows: Vec<ShowSummaryResource>,
    pub walk_throughs: Vec<WalkThroughSummaryResource>,
    pub restaurants: Vec<RestaurantSummaryResource>,
    pub shops: Vec<ShopSummaryResource>,
    pub events: Vec<EventSummaryResource>,
    pub meet_and_greets: Vec<MeetAndGreetSummaryResource>,
    pub version: String,
    pub revisions: RevisionPage,
    pub pending_revisions: u64,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Parks/New")]
pub struct ParkNewProps {}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Parks/Removed")]
pub struct ParkRemovedProps {
    pub id: String,
    pub removed_at: String,
    pub revisions: RevisionPage,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct CreatePark {
    name: Option<String>,
    country: Option<String>,
    status: Option<Value>,
    began: Option<Value>,
    name_history: Sometimes<Option<Value>>,
    status_history: Sometimes<Option<Value>>,
    areas: Sometimes<Option<Value>>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeName {
    pub(super) name: Option<String>,
    pub(super) operation: String,
    pub(super) first_used: Option<String>,
    pub(super) version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeCountry {
    pub(super) country: Option<String>,
    pub(super) version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeStatus {
    pub(super) status: Option<Value>,
    pub(super) began: Option<Value>,
    pub(super) operation: String,
    pub(super) version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeAreas {
    areas: Value,
    version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeNameHistory {
    pub(super) name_history: Value,
    pub(super) version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeOperatorHistory {
    pub(super) operator_history: Value,
    pub(super) version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeStatusHistory {
    pub(super) status_history: Value,
    pub(super) version: String,
}

/// Extracts the UUIDv7 from `<uuid>` or `<uuid>-<slug>`.
pub(super) fn parse_park_id(param: &str) -> Option<Uuid> {
    parse_record_id(param)
}

pub(super) fn parse_record_id(param: &str) -> Option<Uuid> {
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

pub async fn show(Params(path): Params<ParkSlugPath>, auth: Auth<User>) -> laravel::Result<Page> {
    let Some(id) = parse_park_id(&path.park) else {
        return Ok(not_found::show().await);
    };
    let current = if let Some(record) = Park::find(id).await? {
        let version = record.version.to_string();
        load_current_park_resource(record)
            .await?
            .map(|park| (park, version))
    } else {
        None
    };
    let Some((park, version)) = current else {
        if let Some(removed_at) = record_removed_at(RecordType::Park, id).await? {
            head::merge(Head::new().title("Park removed"));
            return Ok(typegen::render(ParkRemovedProps {
                id: id.to_string(),
                removed_at,
                revisions: list_revisions(
                    RevisionScope::Record(RecordType::Park, id),
                    None,
                    DEFAULT_LIMIT,
                )
                .await?,
            })
            .with_status(410));
        }
        return Ok(not_found::show().await);
    };
    let revisions = list_revisions(
        RevisionScope::Record(RecordType::Park, id),
        None,
        DEFAULT_LIMIT,
    )
    .await?;
    let user = auth.user().await?;
    let operators = if user.as_ref().is_some_and(User::has_completed_onboarding) {
        operator_choices().await?
    } else {
        Vec::new()
    };
    let resorts = if user.as_ref().is_some_and(User::has_completed_onboarding) {
        resort_choices(&park.country).await?
    } else {
        Vec::new()
    };
    let resort = park.resort.as_ref().map(|resort| ResortLink {
        id: resort.id.clone(),
        name: resort.name.clone(),
        slug: record_slug(&resort.name),
    });
    let pending_revisions = if let Some(user) = user {
        Revision::query()
            .filter(Revision::record_type.eq(RecordType::Park))
            .filter(Revision::record_id.eq(id))
            .filter(Revision::contributor_id.eq(user.id))
            .filter(Revision::state.eq(RevisionState::Pending))
            .count()
            .await?
    } else {
        0
    };
    let rides = list_park_rides(id).await?;
    let shows = list_park_shows(id).await?;
    let walk_throughs = list_park_walk_throughs(id).await?;
    let restaurants = list_park_restaurants(id).await?;
    let shops = list_park_shops(id).await?;
    let events = list_park_events(id).await?;
    let meet_and_greets = list_park_meet_and_greets(id).await?;
    let browse = browse_park(id).await.map_err(laravel::report).ok();
    head::merge(Head::new().title(park.name.clone()));
    Ok(typegen::render(ParkShowProps {
        park,
        resort,
        resorts,
        browse,
        operators,
        rides,
        shows,
        walk_throughs,
        restaurants,
        shops,
        events,
        meet_and_greets,
        version,
        revisions,
        pending_revisions,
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
    let create_path: Option<String> = match request.path() {
        "/parks" | "/parks/new" => Some("/parks/new".to_string()),
        "/resorts" | "/resorts/new" => Some("/resorts/new".to_string()),
        path if path.starts_with("/resorts/")
            && (path.ends_with("/hotels/new") || path.ends_with("/districts/new")) =>
        {
            Some(path.to_string())
        }
        path if path.starts_with("/resorts/")
            && (path.ends_with("/hotels") || path.ends_with("/districts")) =>
        {
            Some(format!("{path}/new"))
        }
        _ => None,
    };
    let Some(user) = auth.user().await? else {
        let path = create_path.as_deref().unwrap_or_else(|| {
            request
                .path()
                .rsplit_once('/')
                .map_or("/parks", |(path, _)| path)
        });
        return Ok(Redirect::to(url::route(sign_in_page, [("redirect", path)])?).into_response());
    };
    if create_path.as_deref() == Some(request.path())
        && user.needs_terms()
        && !request.session()?.has("errors")
    {
        let return_to = request
            .uri()
            .path_and_query()
            .map_or(request.path(), |path| path.as_str());
        return Ok(
            Redirect::to(url::route(accept_terms_page, [("redirect", return_to)])?).into_response(),
        );
    }
    Ok(next.run(request).await)
}

pub(super) fn name_field(value: Option<String>) -> Option<String> {
    value.filter(|name| !name.trim().is_empty())
}

pub(super) fn country_field(value: Option<String>) -> Option<Country> {
    value.and_then(|value| Country::try_from(value).ok())
}

pub async fn store(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    form: ValidRequest<CreatePark>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let mut raw = park_json(&request);
    let status = raw
        .remove("status")
        .or(form.status)
        .filter(|value| !value.is_null() && value.as_str() != Some(""));
    let began = raw
        .remove("began")
        .or(form.began)
        .filter(|value| !value.is_null() && value.as_str() != Some(""));
    let name = name_field(form.name);
    let country = match (
        name.is_some() || !form.name_history.is_missing(),
        country_field(form.country),
    ) {
        (true, Some(country)) => country,
        (false, None) => {
            invalid!(name => "Enter the Park’s name.", country => "Choose the Park’s country.")
        }
        (false, _) => invalid!(name => "Enter the Park’s name."),
        (_, None) => invalid!(country => "Choose the Park’s country."),
    };
    let mut sent = |field: &str, value: Sometimes<Option<Value>>| {
        raw.remove(field).or_else(|| match value {
            Sometimes::Missing => None,
            Sometimes::Present(value) => Some(value.unwrap_or_default()),
        })
    };
    let status_history = match (status, sent("status_history", form.status_history)) {
        (Some(_), Some(_)) => invalid!(status => "Send either a Status or a Status History."),
        (Some(status), None) => Some(json!([{ "status": status, "began": began }])),
        (None, _) if began.is_some() => {
            invalid!(status => "Choose the Status that began then, or clear the date.")
        }
        (None, history) => history,
    };
    let edit = match (
        name,
        sent("name_history", form.name_history),
        status_history,
        sent("areas", form.areas),
    ) {
        (Some(name), None, None, None) => ParkSave::Create { name, country },
        (Some(_), Some(_), _, _) => invalid!(name => "Send either a name or a Name History."),
        (name, history, statuses, areas) => ParkSave::Fields(ParkFields {
            country: Some(country),
            names: if let Some(history) = history {
                Some(parse_entries(history, "name_history", "name")?)
            } else {
                name.map(|name| {
                    vec![NameHistoryEntry {
                        name,
                        first_used: None,
                    }]
                })
            },
            statuses: statuses.map(status_entries).transpose()?,
            areas: areas
                .map(|areas| parse_entries(areas, "areas", "areas"))
                .transpose()?,
            operators: None,
        }),
    };
    let Some(park) = saved(Park::save_revision(None, user.id, edit).await?)? else {
        return Ok(Redirect::to("/settings?created=pending#your-revisions"));
    };
    let slug = record_slug(&park.name);
    let param = if slug.is_empty() {
        park.id.to_string()
    } else {
        format!("{}-{slug}", park.id)
    };
    Ok(Redirect::to(format!("/parks/{param}")))
}

pub(super) fn record_slug(name: &str) -> String {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase()
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeResort {
    resort_id: Option<String>,
    version: String,
}

pub async fn change_resort(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<ParkSlugPath>,
    Valid(form): Valid<ChangeResort>,
) -> laravel::Result<Redirect> {
    let resort = match form.resort_id.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => match Uuid::parse_str(value) {
            Ok(id) => Some(id),
            Err(_) => invalid!(resort_id => "Choose an existing Resort."),
        },
        None => None,
    };
    edit_park(
        user.id,
        &path.park,
        &form.version,
        ParkSave::ChangeResort(resort),
    )
    .await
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

pub async fn change_status(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<ParkSlugPath>,
    form: ValidRequest<ChangeStatus>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let mut raw = park_json(&request);
    let status = raw
        .remove("status")
        .or(form.status)
        .filter(|value| value.as_str() != Some(""));
    let began = raw.remove("began").or(form.began);
    let entry = status_entries(json!([{ "status": status, "began": began }]))?.remove(0);
    let replace = match form.operation.as_str() {
        "add" => false,
        "fix" => true,
        _ => invalid!(save => "Choose how the Status changed."),
    };
    edit_park(
        user.id,
        &path.park,
        &form.version,
        ParkSave::ChangeStatus { entry, replace },
    )
    .await
}

pub async fn change_areas(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<ParkSlugPath>,
    form: ValidRequest<ChangeAreas>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request).remove("areas").unwrap_or(form.areas);
    let areas: Vec<AreaSave> = parse_entries(value, "areas", "areas")?;
    edit_park(
        user.id,
        &path.park,
        &form.version,
        ParkSave::Fields(ParkFields {
            areas: Some(areas),
            ..ParkFields::default()
        }),
    )
    .await
}

pub async fn change_name_history(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<ParkSlugPath>,
    form: ValidRequest<ChangeNameHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("name_history")
        .unwrap_or(form.name_history);
    let names = parse_entries(value, "name_history", "name")?;
    edit_park(
        user.id,
        &path.park,
        &form.version,
        ParkSave::Fields(ParkFields {
            names: Some(names),
            ..ParkFields::default()
        }),
    )
    .await
}

pub async fn change_status_history(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<ParkSlugPath>,
    form: ValidRequest<ChangeStatusHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("status_history")
        .unwrap_or(form.status_history);
    let statuses = status_entries(value)?;
    edit_park(
        user.id,
        &path.park,
        &form.version,
        ParkSave::Fields(ParkFields {
            statuses: Some(statuses),
            ..ParkFields::default()
        }),
    )
    .await
}

pub async fn change_operator_history(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
    Params(path): Params<ParkSlugPath>,
    form: ValidRequest<ChangeOperatorHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("operator_history")
        .unwrap_or(form.operator_history);
    let operators = operator_entries(value)?;
    edit_park(
        user.id,
        &path.park,
        &form.version,
        ParkSave::Fields(ParkFields {
            operators: Some(operators),
            ..ParkFields::default()
        }),
    )
    .await
}

// Section names are saved as entered and Partial Dates must match their exact syntax.
pub(super) fn park_json(request: &Request) -> Map<String, Value> {
    request
        .content()
        .and_then(|bytes| serde_json::from_slice(bytes).ok())
        .unwrap_or_default()
}

pub(super) fn parse_entries<T: DeserializeOwned>(
    value: Value,
    section: &str,
    field: &str,
) -> Result<Vec<T>, InvalidInput> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let path = error.path().to_string();
        let message = error.into_inner().to_string();
        let mut errors = InvalidInput::new().with(field, &message);
        if path.starts_with('[') {
            errors.add(format!("{section}{path}"), message);
        }
        errors
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusDraft {
    status: Option<Value>,
    began: Option<Value>,
}

pub(super) fn status_entries(value: Value) -> Result<Vec<StatusHistoryEntry>, InvalidInput> {
    let Value::Array(rows) = value else {
        return Err(InvalidInput::new().with("status", "Send a list of Status History entries."));
    };
    let mut errors = InvalidInput::new();
    if rows.iter().any(|row| {
        row.as_object()
            .is_some_and(|fields| fields.get("status").is_none_or(Value::is_null))
    }) {
        errors.add("status", "Choose a Status.");
    }
    let mut entries = Vec::with_capacity(rows.len());
    for (index, row) in rows.into_iter().enumerate() {
        let draft: StatusDraft = match serde_json::from_value(row) {
            Ok(draft) => draft,
            Err(error) => {
                status_error(&mut errors, index, "status", error.to_string());
                continue;
            }
        };
        let status = match draft.status {
            Some(status) => status_part::<ParkStatus>(status, &mut errors, index, "status"),
            None => {
                status_error(&mut errors, index, "status", "Choose a Status.".to_owned());
                None
            }
        };
        let began = draft
            .began
            .and_then(|began| status_part(began, &mut errors, index, "began"));
        if let Some(status) = status {
            entries.push(StatusHistoryEntry { status, began });
        }
    }
    if errors.is_empty() {
        Ok(entries)
    } else {
        Err(errors)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OperatorDraft {
    operator: Option<Value>,
    took_over: Option<Value>,
}

pub(super) fn operator_entries(value: Value) -> Result<Vec<OperatorHistorySave>, InvalidInput> {
    let Value::Array(rows) = value else {
        return Err(InvalidInput::new().with(
            "operator_history",
            "Send a list of Operator History entries.",
        ));
    };
    let mut errors = InvalidInput::new();
    let mut entries = Vec::with_capacity(rows.len());
    for (index, row) in rows.into_iter().enumerate() {
        let mut refuse = |field: &str, message: &str| {
            if !errors.errors().contains_key("operator_history") {
                errors.add("operator_history", message);
            }
            errors.add(format!("operator_history[{index}].{field}"), message);
        };
        let draft: OperatorDraft = match serde_json::from_value(row) {
            Ok(draft) => draft,
            Err(error) => {
                refuse("operator", &error.to_string());
                continue;
            }
        };
        let operator = match draft.operator.map(serde_json::from_value::<Uuid>) {
            Some(Ok(operator)) => Some(operator),
            Some(Err(_)) => {
                refuse("operator", "Choose an existing Operator.");
                None
            }
            None => {
                refuse("operator", "Choose an Operator.");
                None
            }
        };
        let took_over = match draft.took_over.map(serde_json::from_value) {
            Some(Ok(date)) => Some(date),
            Some(Err(error)) => {
                refuse("took_over", &error.to_string());
                None
            }
            None => None,
        };
        if let Some(operator) = operator {
            entries.push(OperatorHistorySave {
                operator,
                took_over,
            });
        }
    }
    if errors.is_empty() {
        Ok(entries)
    } else {
        Err(errors)
    }
}

fn status_part<T: DeserializeOwned>(
    value: Value,
    errors: &mut InvalidInput,
    index: usize,
    field: &str,
) -> Option<T> {
    match serde_json::from_value(value) {
        Ok(value) => Some(value),
        Err(error) => {
            status_error(errors, index, field, error.to_string());
            None
        }
    }
}

fn status_error(errors: &mut InvalidInput, index: usize, field: &str, message: String) {
    if !errors.errors().contains_key(field) {
        errors.add(field, &message);
    }
    errors.add(format!("status_history[{index}].{field}"), message);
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

fn saved(result: ParkSaveResult) -> laravel::Result<Option<Park>> {
    match result {
        ParkSaveResult::Saved(park) => Ok(Some(park)),
        ParkSaveResult::Pending => Ok(None),
        ParkSaveResult::NotFound => Err(laravel::abort(404)),
        ParkSaveResult::Stale => {
            invalid!(save => "This Park changed while you were editing. Reload the page and try again.")
        }
        ParkSaveResult::Unchanged => invalid!(save => "This save changes nothing."),
        ParkSaveResult::TermsOutdated => {
            invalid!(terms_outdated => "Accept the current contributor terms before saving.", save => "Accept the current contributor terms before saving.")
        }
        ParkSaveResult::Banned => invalid!(save => BANNED),
        ParkSaveResult::NotOnboarded => {
            invalid!(save => "Finish setting up your account before saving.")
        }
        ParkSaveResult::UnsupportedEdit => {
            invalid!(save => "This edit cannot be applied to the Park.")
        }
        ParkSaveResult::Invalid(error) => {
            let message = error.to_string();
            match error {
                InvalidParkSave::EmptyNameHistory => invalid!(name => message),
                InvalidParkSave::BlankName(index) => invalid!(
                    name => "Enter the Park’s name.",
                    format!("name_history[{index}].name") => "Enter the Park’s name."
                ),
                InvalidParkSave::BlankArea(index) => invalid!(
                    areas => "Enter the Area’s name.",
                    format!("areas[{index}].name") => "Enter the Area’s name."
                ),
                InvalidParkSave::UnknownArea(index, _)
                | InvalidParkSave::DuplicateArea(index, _) => {
                    invalid!(areas => &message, format!("areas[{index}].id") => message)
                }
                InvalidParkSave::UnknownOperator(index) => invalid!(
                    operator_history => "Choose an existing Operator.",
                    format!("operator_history[{index}].operator") => "Choose an existing Operator."
                ),
                InvalidParkSave::UnknownResort => invalid!(resort_id => message),
                InvalidParkSave::ResortCountryMismatch => {
                    invalid!(resort_id => &message, country => message)
                }
            }
        }
    }
}
