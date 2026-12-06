//! The maintainer's commands for roles, review, bans and Deletes, from `padb-api admin`, for what has no UI yet or
//! needs no account: only in-process, never over HTTP. See ADR 0003, ADR 0013 and ADR 0014

use sqlx::PgPool;
use uuid::Uuid;

use crate::contributor::{ContributorId, Role};
use crate::parks::{self, ParkId};
use crate::review;
use crate::revision::{RevisionId, RevisionState};

/// How to call `padb-api admin`.
const USAGE: &str = "padb-api admin set-role <username> <role>\npadb-api admin promote <username>\npadb-api admin ban <username>\npadb-api admin unban <username>\npadb-api admin delete park <id> --as <username> [--reason <reason>]";

/// The `role` enum's values, from least to most trusted.
pub const ROLES: [&str; 4] = ["contributor", "trusted_contributor", "moderator", "admin"];

/// Runs the `padb-api admin` command `args`, returning what changed, or what went wrong.
///
/// Each finds its Contributor by username, in any case; the system Contributor is no one's account, so isn't found.
///
/// * `set-role <username> <role>` gives them `role`, any of `ROLES`, up or down, recording the system Contributor as
///   who changed it, and when. Setting the role they have changes nothing.
/// * `promote <username>` passes them through review, so their saves go live from the next one on. Promoting again
///   keeps when they first passed. See ADR 0013
/// * `ban <username>` refuses their every write from the next one on, with no new sign-in needed, since each write
///   checks, recording the system Contributor as who banned them. Banning again keeps who first banned them, and when.
/// * `unban <username>` lets them write again, clearing who banned them.
/// * `delete park <id> --as <username> [--reason <reason>]` Deletes the Park `id` as the Admin `username`: Rejects its
///   creation, unless Rejected already, which Removes it, then erases the content of every Revision of it, leaving
///   `reason`, which is public, as the creation's `rejected_reason`. See ADR 0003 and ADR 0012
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
            // Setting the role they have changes nothing, not even who last changed it. See ADR 0013
            let changed = sqlx::query!(
                "UPDATE contributor
                 SET role = $2::text::role, role_changed_at = now(), role_changed_by = $3
                 WHERE id = $1 AND role <> $2::text::role",
                found.id as _,
                role,
                ContributorId::SYSTEM as _,
            )
            .execute(db)
            .await
            .map_err(|error| error.to_string())?;
            if changed.rows_affected() == 0 {
                return Ok(format!("{} is already {role}", found.username));
            }
            Ok(format!("{} is now {role}", found.username))
        }
        [command, username] if command == "promote" => {
            let found = named(db, username).await?;
            sqlx::query!(
                "UPDATE contributor SET review_passed_at = coalesce(review_passed_at, now()) WHERE id = $1",
                found.id as _,
            )
            .execute(db)
            .await
            .map_err(|error| error.to_string())?;
            Ok(format!("{} has passed review", found.username))
        }
        [command, username] if command == "ban" => {
            let found = named(db, username).await?;
            sqlx::query!(
                // Banning again keeps who first banned them, and when. See ADR 0013
                "UPDATE contributor
                 SET banned_at = coalesce(banned_at, now()), banned_by = coalesce(banned_by, $2)
                 WHERE id = $1",
                found.id as _,
                ContributorId::SYSTEM as _,
            )
            .execute(db)
            .await
            .map_err(|error| error.to_string())?;
            Ok(format!("{} is banned", found.username))
        }
        [command, username] if command == "unban" => {
            let found = named(db, username).await?;
            sqlx::query!(
                "UPDATE contributor SET banned_at = NULL, banned_by = NULL WHERE id = $1",
                found.id as _,
            )
            .execute(db)
            .await
            .map_err(|error| error.to_string())?;
            Ok(format!("{} is no longer banned", found.username))
        }
        [command, kind, id, flag, username, rest @ ..]
            if command == "delete" && kind == "park" && flag == "--as" =>
        {
            let reason = match rest {
                [] => None,
                [flag, reason] if flag == "--reason" => deletion_reason(reason)?,
                _ => return Err(format!("unknown command; use one of:\n{USAGE}")),
            };
            let admin = named(db, username).await?;
            if admin.role != Role::Admin {
                return Err(format!("{} is not an Admin", admin.username));
            }
            // As every write over HTTP checks. See ADR 0013
            if admin.banned {
                return Err(format!("{} is banned", admin.username));
            }
            let id: Uuid = id.parse().map_err(|_| format!("{id:?} is not an ID"))?;
            delete_park(db, ParkId::from(id), admin.id, reason.as_deref()).await?;
            Ok(format!("Park {id} is Deleted"))
        }
        _ => Err(format!("unknown command; use one of:\n{USAGE}")),
    }
}

/// `reason` trimmed, None if blank, or refused when longer than a Rejection's reason may be.
fn deletion_reason(reason: &str) -> Result<Option<String>, String> {
    let reason = reason.trim();
    if reason.chars().count() > review::MAX_REASON_LENGTH {
        return Err(format!(
            "the reason is too long; use at most {} characters",
            review::MAX_REASON_LENGTH
        ));
    }
    Ok(Some(reason.to_owned()).filter(|reason| !reason.is_empty()))
}

/// Deletes the Park `id` as the Admin `admin`, in one transaction: Rejects its creation unless Rejected already, which
/// Removes the Park if it was Accepted, Rejecting its Pending Revisions with it, then empties `changes` and
/// `rejected_reason` on every Revision of it, recording who erased them and when, and leaves `reason` as the creation's
/// public `rejected_reason`. Deleting again keeps the first erasure. See ADR 0003 and ADR 0012
async fn delete_park(
    db: &PgPool,
    id: ParkId,
    admin: ContributorId,
    reason: Option<&str>,
) -> Result<(), String> {
    let to_message = |error: sqlx::Error| error.to_string();
    let mut tx = db.begin().await.map_err(to_message)?;
    // Every Revision of it, held until the Delete ends, so a concurrent Accept or Reject waits, then finds the Park
    // gone. The first is its creation
    let revisions = sqlx::query!(
        "SELECT id, state FROM revision WHERE record_type = 'park' AND record_id = $1 ORDER BY id FOR UPDATE",
        id as _,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(to_message)?;
    let creation = revisions
        .first()
        .ok_or_else(|| format!("no Park has the ID {id}"))?;
    let state: RevisionState = creation.state.parse()?;
    if state != RevisionState::Rejected {
        if state == RevisionState::Accepted {
            parks::remove_park(&mut tx, id, admin)
                .await
                .map_err(|error| error.into_message())?;
        }
        review::mark_rejected(&mut tx, RevisionId::from(creation.id), admin, None, &[])
            .await
            .map_err(to_message)?;
    }
    sqlx::query!(
        "UPDATE revision SET changes = '{}', rejected_reason = CASE WHEN id = $3 THEN $4 END,
             erased_by = coalesce(erased_by, $2), erased_at = coalesce(erased_at, clock_timestamp())
         WHERE record_type = 'park' AND record_id = $1",
        id as _,
        admin as _,
        creation.id,
        reason,
    )
    .execute(&mut *tx)
    .await
    .map_err(to_message)?;
    tx.commit().await.map_err(to_message)
}

/// A Contributor found by username, with the username in the case they chose.
struct Found {
    id: ContributorId,
    username: String,
    role: Role,
    banned: bool,
}

/// The Contributor with `username`, in any case, or that no Contributor has it. Never the system Contributor, which
/// has no Better Auth user. See ADR 0013
async fn named(db: &PgPool, username: &str) -> Result<Found, String> {
    sqlx::query_as!(
        Found,
        r#"SELECT id AS "id: ContributorId", username, role AS "role: Role", banned_at IS NOT NULL AS "banned!"
         FROM contributor
         WHERE lower(username) = lower($1) AND auth_user_id IS NOT NULL"#,
        username,
    )
    .fetch_optional(db)
    .await
    .map_err(|error| error.to_string())?
    .ok_or_else(|| format!("no Contributor has the username {username:?}"))
}
