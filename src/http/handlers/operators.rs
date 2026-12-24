//! Web pages and form handlers for Operators. See ADR 0025.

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

use crate::http::resources::operator::{
    OperatorParkResource, OperatorRefResource, OperatorResource, current_operator,
    list_operator_parks, list_operators,
};
use crate::http::resources::{
    DEFAULT_LIMIT, RevisionPage, RevisionScope, list_revisions, record_removed_at,
};
use crate::models::moderation::BANNED;
use crate::models::{
    Country, NameHistoryEntry, Operator, OperatorSave, OperatorSaveResult, PartialDate, RecordType,
    Revision, RevisionState, User,
};

use super::accounts::sign_in_page;
use super::not_found;
use super::onboarding::accept_terms_page;
use super::parks::{park_json, parse_entries};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct OperatorPath {
    pub operator: String,
}

pub(super) async fn operator_choices() -> laravel::Result<Vec<OperatorRefResource>> {
    Ok(Operator::query()
        .order_by(Operator::name)
        .order_by(Operator::id)
        .get()
        .await?
        .into_iter()
        .map(OperatorRefResource::from)
        .collect())
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Operators/Index")]
pub struct OperatorsIndexProps {
    operators: Vec<OperatorResource>,
    next: Option<String>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Operators/Show")]
pub struct OperatorShowProps {
    operator: OperatorResource,
    parks: Vec<OperatorParkResource>,
    version: String,
    revisions: RevisionPage,
    pending_revisions: u64,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Operators/New")]
pub struct OperatorNewProps {}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Operators/Removed")]
pub struct OperatorRemovedProps {
    id: String,
    removed_at: String,
    revisions: RevisionPage,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct CreateOperator {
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
    let page = list_operators(None, DEFAULT_LIMIT).await?;
    head::merge(Head::new().title("Operators"));
    Ok(typegen::render(OperatorsIndexProps {
        operators: page.operators,
        next: page.next,
    }))
}

pub async fn show(Params(path): Params<OperatorPath>, auth: Auth<User>) -> laravel::Result<Page> {
    let Ok(id) = Uuid::parse_str(&path.operator) else {
        return Ok(not_found::show().await);
    };
    let current = current_operator(id).await?;
    let removed_at = if current.is_none() {
        record_removed_at(RecordType::Operator, id).await?
    } else {
        None
    };
    if current.is_none() && removed_at.is_none() {
        return Ok(not_found::show().await);
    }
    let revisions = list_revisions(
        RevisionScope::Record(RecordType::Operator, id),
        None,
        DEFAULT_LIMIT,
    )
    .await?;
    if let Some(removed_at) = removed_at {
        head::merge(Head::new().title("Operator removed"));
        return Ok(typegen::render(OperatorRemovedProps {
            id: id.to_string(),
            removed_at,
            revisions,
        })
        .with_status(410));
    }
    let Some((operator, version)) = current else {
        return Ok(not_found::show().await);
    };
    let pending_revisions = if let Some(user) = auth.user().await? {
        Revision::query()
            .filter(Revision::record_type.eq(RecordType::Operator))
            .filter(Revision::record_id.eq(id))
            .filter(Revision::contributor_id.eq(user.id))
            .filter(Revision::state.eq(RevisionState::Pending))
            .count()
            .await?
    } else {
        0
    };
    head::merge(Head::new().title(operator.name.clone()));
    Ok(typegen::render(OperatorShowProps {
        operator,
        parks: list_operator_parks(id).await?,
        version: version.to_string(),
        revisions,
        pending_revisions,
    }))
}

pub async fn new_operator() -> Page {
    head::merge(Head::new().title("New Operator"));
    typegen::render(OperatorNewProps {})
}

#[laravel::http::middleware]
pub async fn require_operator_contributor(
    auth: Auth<User>,
    request: Request,
    next: laravel::http::Next,
) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        let path = if matches!(request.path(), "/operators" | "/operators/new") {
            "/operators/new"
        } else {
            request
                .path()
                .rsplit_once('/')
                .map_or("/operators", |(path, _)| path)
        };
        return Ok(Redirect::to(url::route(sign_in_page, [("redirect", path)])?).into_response());
    };
    if request.path() == "/operators/new" && user.needs_terms() && !request.session()?.has("errors")
    {
        let return_to = request
            .uri()
            .path_and_query()
            .map_or("/operators/new", |path| path.as_str());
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
    form: ValidRequest<CreateOperator>,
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
        (None, None) => invalid!(name => "Enter the Operator’s name."),
    };
    let edit = OperatorSave::Create {
        names,
        country: country(form.country)?,
    };
    let Some(operator) = saved(Operator::save_revision(None, user.id, edit).await?)? else {
        return Ok(Redirect::to("/settings?created=operator#your-revisions"));
    };
    Ok(Redirect::to(format!("/operators/{}", operator.id)))
}

pub async fn change_name(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<OperatorPath>,
    Valid(form): Valid<ChangeName>,
) -> laravel::Result<Redirect> {
    let Some(name) = form.name.filter(|name| !name.trim().is_empty()) else {
        invalid!(name => "Enter the Operator’s name.");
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
        "rename" => OperatorSave::Rename(entry),
        "correct" => OperatorSave::CorrectName(entry),
        _ => invalid!(save => "Choose how the name changed."),
    };
    update(user.id, path, &form.version, edit).await
}

pub async fn change_country(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<OperatorPath>,
    Valid(form): Valid<ChangeCountry>,
) -> laravel::Result<Redirect> {
    update(
        user.id,
        path,
        &form.version,
        OperatorSave::Country(country(form.country)?),
    )
    .await
}

pub async fn change_name_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<OperatorPath>,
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
        OperatorSave::NameHistory(names),
    )
    .await
}

async fn update(
    user: i64,
    path: OperatorPath,
    version: &str,
    edit: OperatorSave,
) -> laravel::Result<Redirect> {
    let id = Uuid::parse_str(&path.operator).map_err(|_| laravel::abort(404))?;
    let Ok(version) = version.parse() else {
        invalid!(save => "Reload the page before saving.")
    };
    saved(Operator::save_revision(Some((id, version)), user, edit).await?)?;
    Ok(Redirect::to(format!("/operators/{id}")))
}

fn saved(result: OperatorSaveResult) -> laravel::Result<Option<Operator>> {
    use OperatorSaveResult::*;
    match result {
        Saved(operator) => Ok(Some(operator)),
        Pending => Ok(None),
        NotFound => Err(laravel::abort(404)),
        Stale => {
            invalid!(save => "This Operator changed while you were editing. Reload the page and try again.")
        }
        Unchanged => invalid!(save => "This save changes nothing."),
        TermsOutdated => {
            invalid!(terms_outdated => "Accept the current contributor terms before saving.", save => "Accept the current contributor terms before saving.")
        }
        Banned => invalid!(save => BANNED),
        NotOnboarded => invalid!(save => "Finish setting up your account before saving."),
        UnsupportedEdit => invalid!(save => "This edit cannot be applied to the Operator."),
        EmptyNameHistory => {
            invalid!(name => "An Operator needs at least one Name History entry.")
        }
        BlankName(index) => {
            invalid!(name => "Enter the Operator’s name.", format!("name_history[{index}].name") => "Enter the Operator’s name.")
        }
    }
}
