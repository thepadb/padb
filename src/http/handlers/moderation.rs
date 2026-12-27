use laravel::auth::{Auth, Authenticated};
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::str::Uuid;
use laravel::url;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::accounts::sign_in_page;
use super::contributors::ContributorPath;
use crate::http::resources::ModeratedApiKey;
use crate::models::moderation::{Moderated, ModerationAction, Moderator, moderate};
use crate::models::{ApiKey, Role, User};

#[laravel::input]
#[validate(authenticated)]
pub struct RoleChange {
    role: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ContributorApiKeyPath {
    username: String,
    api_key: String,
}

#[laravel::query]
pub struct ApiKeySearch {
    prefix: Option<String>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Moderation/ApiKeys")]
pub struct ApiKeySearchProps {
    prefix: String,
    matches: Vec<ApiKeyMatch>,
}

#[derive(Serialize, JsonSchema)]
struct ApiKeyMatch {
    username: String,
    can_block: bool,
    key: ModeratedApiKey,
}

pub async fn api_keys(
    auth: Auth<User>,
    Query(search): Query<ApiKeySearch>,
) -> laravel::Result<Response> {
    let reported = search.prefix.unwrap_or_default();
    let prefix = ApiKey::prefix_of(&reported);
    // A whole key is redirected away, so no page, its URL included, ever repeats it
    if prefix != reported {
        return Ok(
            Redirect::to(url::route(api_keys, [("prefix", prefix.as_str())])?).into_response(),
        );
    }
    let Some(viewer) = auth.user().await? else {
        return Ok(Redirect::to(url::route(
            sign_in_page,
            [("redirect", "/moderation/api-keys")],
        )?)
        .into_response());
    };
    laravel::abort_unless(viewer.may_moderate(), 403)?;
    let mut matches = Vec::new();
    for key in ApiKey::with_prefix(&prefix).await? {
        let Some(owner) = User::find(key.user_id).await? else {
            continue;
        };
        let can_block = key.revoked_at.is_none() && viewer.may_ban(&owner);
        matches.push(ApiKeyMatch {
            username: owner.username.unwrap_or_default(),
            can_block,
            key: key.into(),
        });
    }
    let page: Page = typegen::render(ApiKeySearchProps { prefix, matches });
    Ok(page.into_response())
}

pub async fn block_api_key(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ContributorApiKeyPath>,
) -> laravel::Result<Redirect> {
    let key = Uuid::parse_str(&path.api_key).map_err(|_| laravel::abort(404))?;
    act(&user, &path.username, ModerationAction::BlockApiKey(key)).await
}

pub async fn unblock_api_key(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ContributorApiKeyPath>,
) -> laravel::Result<Redirect> {
    let key = Uuid::parse_str(&path.api_key).map_err(|_| laravel::abort(404))?;
    act(&user, &path.username, ModerationAction::UnblockApiKey(key)).await
}

async fn act(user: &User, username: &str, action: ModerationAction) -> laravel::Result<Redirect> {
    match moderate(Moderator::Contributor(user.id), username, action).await? {
        Moderated::Changed(_) | Moderated::Unchanged(_) => Ok(Redirect::back()),
        Moderated::NotFound => Err(laravel::abort(404)),
        Moderated::Forbidden => Err(laravel::abort(403)),
    }
}

// See ADR 0013.
pub async fn ban(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ContributorPath>,
) -> laravel::Result<Redirect> {
    act(&user, &path.username, ModerationAction::Ban).await
}

pub async fn unban(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ContributorPath>,
) -> laravel::Result<Redirect> {
    act(&user, &path.username, ModerationAction::Unban).await
}

pub async fn change_role(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ContributorPath>,
    Valid(form): Valid<RoleChange>,
) -> laravel::Result<Redirect> {
    let role: Role = form
        .role
        .as_deref()
        .unwrap_or_default()
        .parse()
        .map_err(|_| laravel::abort(400))?;
    act(&user, &path.username, ModerationAction::ChangeRole(role)).await
}

pub async fn promote(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ContributorPath>,
) -> laravel::Result<Redirect> {
    act(&user, &path.username, ModerationAction::Promote).await
}

pub async fn demote(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ContributorPath>,
) -> laravel::Result<Redirect> {
    act(&user, &path.username, ModerationAction::Demote).await
}
