use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::routing::Params;
use serde_json::Value;

use super::contributors::ContributorPath;
use crate::models::moderation::{Moderated, ModerationAction, Moderator, moderate};
use crate::models::{Role, User};

#[laravel::input]
#[validate(authenticated)]
pub struct RoleChange {
    role: Option<String>,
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
    let role: Role = serde_json::from_value(Value::String(form.role.unwrap_or_default()))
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
