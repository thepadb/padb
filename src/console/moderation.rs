use laravel::console::{Console, command};

use crate::models::Role;
use crate::models::moderation::{Moderated, ModerationAction, Moderator, find_account, moderate};

const ROLES: &str = "contributor, trusted_contributor, moderator, admin";

async fn run(username: &str, action: ModerationAction) -> laravel::Result<(String, bool)> {
    run_as(Moderator::System, username, action).await
}

async fn run_as(
    actor: Moderator,
    username: &str,
    action: ModerationAction,
) -> laravel::Result<(String, bool)> {
    match moderate(actor, username, action).await? {
        Moderated::Changed(username) => Ok((username, true)),
        Moderated::Unchanged(username) => Ok((username, false)),
        Moderated::NotFound => Err(laravel::Error::msg(format!(
            "No Contributor has the username {username:?}"
        ))),
        Moderated::Forbidden => Err(laravel::Error::msg(
            "This Contributor cannot make that change",
        )),
    }
}

/// Change a Contributor's role. See ADR 0013
#[command("set-role")]
async fn set_role(
    username: String,
    /// One of contributor, trusted_contributor, moderator or admin
    role: String,
    /// The Moderator or Admin making the change (defaults to the system Contributor)
    #[arg(long = "as")]
    actor: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let parsed: Role = role
        .parse()
        .map_err(|_| laravel::Error::msg(format!("{role:?} is not a role; use one of: {ROLES}")))?;
    let actor = if let Some(actor) = actor {
        let user = find_account(&actor).await?.ok_or_else(|| {
            laravel::Error::msg(format!("No Contributor has the username {actor:?}"))
        })?;
        Moderator::Contributor(user.id)
    } else {
        Moderator::System
    };
    match run_as(actor, &username, ModerationAction::ChangeRole(parsed)).await? {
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
    console.line(format!("{username} is demoted"));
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
