use laravel::auth::{Auth, Authenticated};
use laravel::http::Json;
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::url;
use laravel::validation::invalid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::accounts::sign_in_page;
use crate::models::{ApiKey, User};

const NAME_MAX_LENGTH: usize = 60;

#[derive(Debug, Deserialize)]
pub struct ApiKeyPath {
    api_key: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/ApiKeys")]
pub struct ApiKeysProps {
    keys: Vec<ApiKeyView>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct ApiKeyView {
    id: String,
    name: String,
    prefix: String,
    created_at: String,
    last_used_at: Option<String>,
    blocked: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct CreatedApiKey {
    key: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewApiKey {
    name: Option<String>,
}

pub async fn show(auth: Auth<User>) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(Redirect::to(url::route(
            sign_in_page,
            [("redirect", "/settings/api-keys")],
        )?)
        .into_response());
    };
    let keys = ApiKey::query()
        .filter(ApiKey::user_id.eq(user.id))
        .filter(ApiKey::revoked_at.is_null())
        .latest(ApiKey::id)
        .get()
        .await?
        .into_iter()
        .map(|key| ApiKeyView {
            id: key.id.to_string(),
            name: key.name,
            prefix: key.prefix,
            created_at: key.created_at.to_string(),
            last_used_at: key.last_used_at.map(|date| date.to_string()),
            blocked: key.blocked_at.is_some(),
        })
        .collect();
    let page: Page = typegen::render(ApiKeysProps { keys });
    Ok(page.into_response())
}

// The key is answered as JSON, not flashed to the next page, so it is never stored.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewApiKey>,
) -> laravel::Result<Json<CreatedApiKey>> {
    let name = form.name.unwrap_or_default();
    if name.is_empty() {
        invalid!(name => "Enter a name for the key.");
    }
    if name.chars().count() > NAME_MAX_LENGTH {
        invalid!(name => "Use 60 characters or fewer.");
    }
    let Some(key) = ApiKey::issue(user.id, &name).await? else {
        invalid!(limit => "You already have 5 active keys. Revoke one to create another.");
    };
    Ok(Json(CreatedApiKey { key }))
}

pub async fn revoke(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ApiKeyPath>,
) -> laravel::Result<Redirect> {
    let id = Uuid::parse_str(&path.api_key).map_err(|_| laravel::abort(404))?;
    let revoked = ApiKey::query()
        .filter(ApiKey::id.eq(id))
        .filter(ApiKey::user_id.eq(user.id))
        .filter(ApiKey::revoked_at.is_null())
        .update()
        .revoked_at(laravel::now())
        .await?;
    laravel::abort_unless(revoked == 1, 404)?;
    Ok(Redirect::to("/settings/api-keys"))
}
