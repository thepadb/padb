//! The maintainer's commands for roles, review and bans, from `padb-api admin`, until moderation has a UI: only in-process,
//! never over HTTP. See ADR 0013 and ADR 0014

use sqlx::PgPool;
use uuid::Uuid;

/// How to call `padb-api admin`.
const USAGE: &str = "padb-api admin set-role <username> <role>\npadb-api admin promote <username>\npadb-api admin ban <username>\npadb-api admin unban <username>";

/// The `role` enum's values, from least to most trusted.
pub const ROLES: [&str; 4] = ["contributor", "trusted_contributor", "moderator", "admin"];

/// Runs the `padb-api admin` command `args`, returning what changed, or what went wrong.
///
/// Each finds its Contributor by username, in any case; the system Contributor is no one's account, so isn't found.
///
/// * `set-role <username> <role>` gives them `role`, any of `ROLES`, up or down.
/// * `promote <username>` passes them through review, so their saves go live from the next one on. Promoting again
///   keeps when they first passed. See ADR 0013
/// * `ban <username>` refuses their every write from the next one on, with no new sign-in needed, since each write
///   checks. Banning again keeps when they were first banned.
/// * `unban <username>` lets them write again.
pub async fn run(db: &PgPool, args: &[String]) -> Result<String, String> {
    match args {
        [command, username, role] if command == "set-role" => {
            if !ROLES.contains(&role.as_str()) {
                return Err(format!(
                    "{role:?} is not a role; use one of: {}",
                    ROLES.join(", ")
                ));
            }
            let found = named(db, username).await?;
            sqlx::query!(
                "UPDATE contributor SET role = $2::text::role WHERE id = $1",
                found.id,
                role,
            )
            .execute(db)
            .await
            .map_err(|error| error.to_string())?;
            Ok(format!("{} is now {role}", found.username))
        }
        [command, username] if command == "promote" => {
            let found = named(db, username).await?;
            sqlx::query!(
                "UPDATE contributor SET review_passed_at = coalesce(review_passed_at, now()) WHERE id = $1",
                found.id,
            )
            .execute(db)
            .await
            .map_err(|error| error.to_string())?;
            Ok(format!("{} has passed review", found.username))
        }
        [command, username] if command == "ban" => {
            let found = named(db, username).await?;
            sqlx::query!(
                "UPDATE contributor SET banned_at = coalesce(banned_at, now()) WHERE id = $1",
                found.id,
            )
            .execute(db)
            .await
            .map_err(|error| error.to_string())?;
            Ok(format!("{} is banned", found.username))
        }
        [command, username] if command == "unban" => {
            let found = named(db, username).await?;
            sqlx::query!(
                "UPDATE contributor SET banned_at = NULL WHERE id = $1",
                found.id,
            )
            .execute(db)
            .await
            .map_err(|error| error.to_string())?;
            Ok(format!("{} is no longer banned", found.username))
        }
        _ => Err(format!("unknown command; use one of:\n{USAGE}")),
    }
}

/// A Contributor found by username, with the username in the case they chose.
struct Found {
    id: Uuid,
    username: String,
}

/// The Contributor with `username`, in any case, or that no Contributor has it. Never the system Contributor, which
/// has no Better Auth user. See ADR 0013
async fn named(db: &PgPool, username: &str) -> Result<Found, String> {
    sqlx::query_as!(
        Found,
        "SELECT id, username FROM contributor
         WHERE lower(username) = lower($1) AND auth_user_id IS NOT NULL",
        username,
    )
    .fetch_optional(db)
    .await
    .map_err(|error| error.to_string())?
    .ok_or_else(|| format!("no Contributor has the username {username:?}"))
}
