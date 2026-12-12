use laravel::console::{Console, command};
use serde_json::Value;

use crate::models::Role;
use crate::models::moderation::{Moderated, ModerationAction, Moderator, moderate};

const ROLES: &str = "contributor, trusted_contributor, moderator, admin";

async fn run(username: &str, action: ModerationAction) -> laravel::Result<(String, bool)> {
    match moderate(Moderator::System, username, action).await? {
        Moderated::Changed(username) => Ok((username, true)),
        Moderated::Unchanged(username) => Ok((username, false)),
        Moderated::NotFound | Moderated::Forbidden => Err(laravel::Error::msg(format!(
            "No Contributor has the username {username:?}"
        ))),
    }
}

/// Give a Contributor a role, as the system Contributor. See ADR 0013
#[command("set-role")]
async fn set_role(
    username: String,
    /// One of contributor, trusted_contributor, moderator or admin
    role: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let parsed: Role = serde_json::from_value(Value::String(role.clone()))
        .map_err(|_| laravel::Error::msg(format!("{role:?} is not a role; use one of: {ROLES}")))?;
    match run(&username, ModerationAction::ChangeRole(parsed)).await? {
        (username, true) => console.line(format!("{username} is now {role}")),
        (username, false) => console.line(format!("{username} is already {role}")),
    }
    Ok(())
}

/// Pass a Contributor through review, as the system Contributor. See ADR 0013
#[command("promote")]
async fn promote(username: String, console: &mut Console) -> laravel::Result<()> {
    let (username, _) = run(&username, ModerationAction::Promote).await?;
    console.line(format!("{username} has passed review"));
    Ok(())
}

/// Return a Contributor to review, as the system Contributor. See ADR 0013
#[command("demote")]
async fn demote(username: String, console: &mut Console) -> laravel::Result<()> {
    let (username, _) = run(&username, ModerationAction::Demote).await?;
    console.line(format!("{username} is Demoted"));
    Ok(())
}

/// Ban a Contributor from every save, as the system Contributor. See ADR 0013
#[command("ban")]
async fn ban(username: String, console: &mut Console) -> laravel::Result<()> {
    let (username, _) = run(&username, ModerationAction::Ban).await?;
    console.line(format!("{username} is banned"));
    Ok(())
}

/// Unban a Contributor. See ADR 0013
#[command("unban")]
async fn unban(username: String, console: &mut Console) -> laravel::Result<()> {
    let (username, _) = run(&username, ModerationAction::Unban).await?;
    console.line(format!("{username} is no longer banned"));
    Ok(())
}
