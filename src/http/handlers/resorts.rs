//! Web handlers for Resorts. See ADR 0025, ADR 0026.

use laravel::auth::{Auth, Authenticated};
use laravel::head::{self, Head};
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::validation::{Sometimes, ValidRequest, invalid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::resources::destination::{BrowseContext, browse_resort};
use crate::http::resources::district::DistrictResource;
use crate::http::resources::hotel::HotelResource;
use crate::http::resources::operator::OperatorRefResource;
use crate::http::resources::resort::{ResortResource, load_resort};
use crate::http::resources::{
    DEFAULT_LIMIT, ParkResource, RevisionPage, RevisionScope, list_revisions, record_removed_at,
};
use crate::models::moderation::BANNED;
use crate::models::resort::{
    InvalidResortSave, Resort, ResortFields, ResortSave, ResortSaveResult,
};
use crate::models::{NameHistoryEntry, PartialDate, RecordType, Revision, RevisionState, User};

use super::not_found;
use super::operators::operator_choices;
use super::parks::{
    ChangeCountry, ChangeName, ChangeNameHistory, ChangeOperatorHistory, ChangeStatus,
    ChangeStatusHistory, country_field, name_field, operator_entries, park_json, parse_entries,
    parse_record_id, record_slug, status_entries,
};

#[derive(Debug, Deserialize)]
pub struct ResortPath {
    pub resort: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Resorts/New")]
pub struct ResortNewProps {}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Resorts/Show")]
pub struct ResortShowProps {
    pub resort: ResortResource,
    pub parks: Vec<ParkResource>,
    pub hotels: Vec<HotelResource>,
    pub districts: Vec<DistrictResource>,
    pub browse: Option<BrowseContext>,
    pub version: String,
    pub revisions: RevisionPage,
    pub pending_revisions: u64,
    pub operators: Vec<OperatorRefResource>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Resorts/Removed")]
pub struct ResortRemovedProps {
    pub id: String,
    pub removed_at: String,
    pub revisions: RevisionPage,
}

#[derive(Serialize, JsonSchema)]
pub struct ResortLink {
    pub id: String,
    pub name: String,
    pub slug: String,
}

impl From<Resort> for ResortLink {
    fn from(resort: Resort) -> Self {
        Self {
            id: resort.id.to_string(),
            slug: record_slug(&resort.name),
            name: resort.name,
        }
    }
}

pub(super) async fn resort_choices(country: &str) -> laravel::Result<Vec<ResortLink>> {
    Ok(Resort::query()
        .filter(Resort::country.eq(country))
        .order_by(Resort::name)
        .order_by(Resort::id)
        .get()
        .await?
        .into_iter()
        .map(ResortLink::from)
        .collect())
}

pub async fn new_resort() -> Page {
    head::merge(Head::new().title("New Resort"));
    typegen::render(ResortNewProps {})
}

pub async fn show(Params(path): Params<ResortPath>, auth: Auth<User>) -> laravel::Result<Page> {
    let Some(id) = parse_record_id(&path.resort) else {
        return Ok(not_found::show().await);
    };
    let scope = RevisionScope::Record(RecordType::Resort, id);
    let current = if let Some(resort) = Resort::find(id).await? {
        let version = resort.version.to_string();
        load_resort(resort).await?.map(|detail| (detail, version))
    } else {
        None
    };
    let Some((detail, version)) = current else {
        if let Some(removed_at) = record_removed_at(RecordType::Resort, id).await? {
            head::merge(Head::new().title("Resort removed"));
            return Ok(typegen::render(ResortRemovedProps {
                id: id.to_string(),
                removed_at,
                revisions: list_revisions(scope, None, DEFAULT_LIMIT).await?,
            })
            .with_status(410));
        }
        return Ok(not_found::show().await);
    };
    let user = auth.user().await?;
    let operators = if user.as_ref().is_some_and(User::has_completed_onboarding) {
        operator_choices().await?
    } else {
        Vec::new()
    };
    let pending_revisions = if let Some(user) = user {
        Revision::query()
            .filter(Revision::record_type.eq(RecordType::Resort))
            .filter(Revision::record_id.eq(id))
            .filter(Revision::contributor_id.eq(user.id))
            .filter(Revision::state.eq(RevisionState::Pending))
            .count()
            .await?
    } else {
        0
    };
    let browse = browse_resort(id, &detail.resort.country)
        .await
        .map_err(laravel::report)
        .ok();
    head::merge(Head::new().title(detail.resort.name.clone()));
    Ok(typegen::render(ResortShowProps {
        resort: detail.resort,
        parks: detail.parks,
        hotels: detail.hotels,
        districts: detail.districts,
        browse,
        version,
        revisions: list_revisions(scope, None, DEFAULT_LIMIT).await?,
        pending_revisions,
        operators,
    }))
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct CreateResort {
    name: Option<String>,
    country: Option<String>,
    status: Option<Value>,
    began: Option<Value>,
    name_history: Sometimes<Option<Value>>,
    status_history: Sometimes<Option<Value>>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<CreateResort>,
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
            invalid!(name => "Enter the Resort’s name.", country => "Choose the Resort’s country.")
        }
        (false, _) => invalid!(name => "Enter the Resort’s name."),
        (_, None) => invalid!(country => "Choose the Resort’s country."),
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
    ) {
        (Some(name), None, None) => ResortSave::Create { name, country },
        (Some(_), Some(_), _) => invalid!(name => "Send either a name or a Name History."),
        (name, history, statuses) => ResortSave::Fields(ResortFields {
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
            ..ResortFields::default()
        }),
    };
    let Some(resort) = saved(Resort::save_revision(None, user.id, edit).await?)? else {
        return Ok(Redirect::to("/settings?created=resort#your-revisions"));
    };
    let slug = record_slug(&resort.name);
    let param = if slug.is_empty() {
        resort.id.to_string()
    } else {
        format!("{}-{slug}", resort.id)
    };
    Ok(Redirect::to(format!("/resorts/{param}")))
}

pub async fn change_name(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ResortPath>,
    Valid(form): Valid<ChangeName>,
) -> laravel::Result<Redirect> {
    let Some(name) = name_field(form.name) else {
        invalid!(name => "Enter the Resort’s name.");
    };
    let first_used = match form.first_used.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => match PartialDate::parse(value) {
            Some(date) => Some(date),
            None => invalid!(first_used => "Enter a year, a month and year, or a full date."),
        },
        None => None,
    };
    let edit = match form.operation.as_str() {
        "rename" => ResortSave::Rename { name, first_used },
        "correct" => ResortSave::CorrectName { name, first_used },
        _ => invalid!(save => "Choose how the name changed."),
    };
    edit_resort(user.id, &path.resort, &form.version, edit).await
}

pub async fn change_country(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ResortPath>,
    Valid(form): Valid<ChangeCountry>,
) -> laravel::Result<Redirect> {
    let Some(country) = country_field(form.country) else {
        invalid!(country => "Choose the Resort’s country.");
    };
    edit_resort(
        user.id,
        &path.resort,
        &form.version,
        ResortSave::ChangeCountry(country),
    )
    .await
}

pub async fn change_status(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ResortPath>,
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
    edit_resort(
        user.id,
        &path.resort,
        &form.version,
        ResortSave::ChangeStatus { entry, replace },
    )
    .await
}

pub async fn change_name_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ResortPath>,
    form: ValidRequest<ChangeNameHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("name_history")
        .unwrap_or(form.name_history);
    let names = parse_entries(value, "name_history", "name")?;
    edit_resort(
        user.id,
        &path.resort,
        &form.version,
        ResortSave::Fields(ResortFields {
            names: Some(names),
            ..ResortFields::default()
        }),
    )
    .await
}

pub async fn change_status_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ResortPath>,
    form: ValidRequest<ChangeStatusHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("status_history")
        .unwrap_or(form.status_history);
    let statuses = status_entries(value)?;
    edit_resort(
        user.id,
        &path.resort,
        &form.version,
        ResortSave::Fields(ResortFields {
            statuses: Some(statuses),
            ..ResortFields::default()
        }),
    )
    .await
}

pub async fn change_operator_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ResortPath>,
    form: ValidRequest<ChangeOperatorHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("operator_history")
        .unwrap_or(form.operator_history);
    let operators = operator_entries(value)?;
    edit_resort(
        user.id,
        &path.resort,
        &form.version,
        ResortSave::Fields(ResortFields {
            operators: Some(operators),
            ..ResortFields::default()
        }),
    )
    .await
}

async fn edit_resort(
    user: i64,
    path: &str,
    version: &str,
    edit: ResortSave,
) -> laravel::Result<Redirect> {
    let Some(id) = parse_record_id(path) else {
        return Err(laravel::abort(404));
    };
    let Ok(version) = version.parse() else {
        invalid!(save => "Reload the page before saving.");
    };
    saved(Resort::save_revision(Some((id, version)), user, edit).await?)?;
    Ok(Redirect::to(format!("/resorts/{path}")))
}

fn saved(result: ResortSaveResult) -> laravel::Result<Option<Resort>> {
    match result {
        ResortSaveResult::Saved(resort) => Ok(Some(resort)),
        ResortSaveResult::Pending => Ok(None),
        ResortSaveResult::NotFound => Err(laravel::abort(404)),
        ResortSaveResult::Stale => {
            invalid!(save => "This Resort changed while you were editing. Reload the page and try again.")
        }
        ResortSaveResult::Unchanged => invalid!(save => "This save changes nothing."),
        ResortSaveResult::TermsOutdated => {
            invalid!(terms_outdated => "Accept the current contributor terms before saving.", save => "Accept the current contributor terms before saving.")
        }
        ResortSaveResult::Banned => invalid!(save => BANNED),
        ResortSaveResult::NotOnboarded => {
            invalid!(save => "Finish setting up your account before saving.")
        }
        ResortSaveResult::UnsupportedEdit => {
            invalid!(save => "This edit cannot be applied to the Resort.")
        }
        ResortSaveResult::Invalid(error) => {
            let message = error.to_string();
            match error {
                InvalidResortSave::EmptyNameHistory => invalid!(name => message),
                InvalidResortSave::BlankName(index) => invalid!(
                    name => "Enter the Resort’s name.",
                    format!("name_history[{index}].name") => "Enter the Resort’s name."
                ),
                InvalidResortSave::ParksInAnotherCountry => invalid!(country => message),
                InvalidResortSave::UnknownOperator(index) => invalid!(
                    operator_history => "Choose an existing Operator.",
                    format!("operator_history[{index}].operator") => "Choose an existing Operator."
                ),
            }
        }
    }
}
