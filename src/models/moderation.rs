use laravel::db;
use laravel::model::update;

use crate::models::{Role, User};

pub const BANNED: &str = "Your account is banned from editing.";

/// Who is moderating: a signed-in Moderator or Admin, or the system Contributor from the command line.
#[derive(Clone, Copy)]
pub enum Moderator {
    System,
    Contributor(i64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModerationAction {
    Ban,
    Unban,
    ChangeRole(Role),
    Promote,
    Demote,
}

pub enum Moderated {
    Changed(String),
    Unchanged(String),
    NotFound,
    Forbidden,
}

// See ADR 0013.
impl User {
    pub fn may_moderate(&self) -> bool {
        self.is_contributor()
            && !self.needs_terms()
            && self.banned_at.is_none()
            && self.role.can_accept()
    }

    pub fn may_ban(&self, target: &User) -> bool {
        self.may_moderate()
            && self.id != target.id
            && (self.role == Role::Admin || target.role < Role::Moderator)
    }

    pub fn may_change_role(&self, target: &User, role: Role) -> bool {
        self.may_moderate()
            && self.id != target.id
            && (self.role == Role::Admin
                || (target.role < Role::Moderator && role < Role::Moderator))
    }

    pub fn may_change_standing(&self, target: &User) -> bool {
        self.may_moderate() && self.id != target.id
    }

    fn may(&self, action: ModerationAction, target: &User) -> bool {
        match action {
            ModerationAction::Ban | ModerationAction::Unban => self.may_ban(target),
            ModerationAction::ChangeRole(role) => self.may_change_role(target, role),
            ModerationAction::Promote | ModerationAction::Demote => {
                self.may_change_standing(target)
            }
        }
    }
}

/// The onboarded account with `username`, in any case; never the system Contributor or a deleted one.
pub async fn find_account(username: &str) -> laravel::Result<Option<User>> {
    let id = db::query!(
        "SELECT id FROM users WHERE lower(username) = lower({username})
           AND email IS NOT NULL AND terms_accepted_at IS NOT NULL"
    )
    .scalar::<i64>()
    .await?;
    Ok(match id {
        Some(id) => User::find(id).await?,
        None => None,
    })
}

async fn system_id() -> laravel::Result<i64> {
    db::query!("SELECT id FROM users WHERE username = 'system'")
        .scalar::<i64>()
        .await?
        .ok_or_else(|| laravel::Error::msg("The system Contributor is missing"))
}

/// Bans, unbans, changes the role of, promotes or Demotes `username`, holding both accounts until it is done so
/// neither's role nor ban changes meanwhile. Banning again keeps who first banned them; promoting again keeps when
/// they first passed; setting the role they have records nothing. See ADR 0013
pub async fn moderate(
    moderator: Moderator,
    username: &str,
    action: ModerationAction,
) -> laravel::Result<Moderated> {
    let username = username.to_owned();
    db::transaction(async move |_| {
        let actor_id = match moderator {
            Moderator::System => system_id().await?,
            Moderator::Contributor(id) => id,
        };
        // Refuses before looking the username up, so only a Moderator or Admin learns whether an account exists
        if let Moderator::Contributor(id) = moderator {
            let actor = User::find(id).await?;
            if !actor.as_ref().is_some_and(User::may_moderate)
                || (matches!(action, ModerationAction::ChangeRole(role) if role >= Role::Moderator)
                    && actor.is_some_and(|actor| actor.role != Role::Admin))
            {
                return Ok(Moderated::Forbidden);
            }
        }
        let Some(found) = find_account(&username).await? else {
            return Ok(Moderated::NotFound);
        };
        let users = User::query()
            .filter(User::id.eq(actor_id) | User::id.eq(found.id))
            .order_by(User::id)
            .lock_for_update()
            .get()
            .await?;
        let Some(mut target) = users
            .iter()
            .find(|user| user.id == found.id && user.email.is_some() && user.is_contributor())
            .cloned()
        else {
            return Ok(Moderated::NotFound);
        };
        if let Moderator::Contributor(_) = moderator {
            let allowed = users
                .iter()
                .find(|user| user.id == actor_id)
                .is_some_and(|actor| actor.may(action, &target));
            if !allowed {
                return Ok(Moderated::Forbidden);
            }
        }
        let changed = match action {
            ModerationAction::Ban if target.banned_at.is_none() => {
                update!(target {
                    banned_at: laravel::now(),
                    banned_by: actor_id,
                })
                .await?;
                true
            }
            ModerationAction::Unban if target.banned_at.is_some() => {
                update!(target {
                    banned_at: None,
                    banned_by: None,
                })
                .await?;
                true
            }
            ModerationAction::ChangeRole(role) if target.role != role => {
                update!(target {
                    role: role,
                    role_changed_at: laravel::now(),
                    role_changed_by: actor_id,
                })
                .await?;
                true
            }
            ModerationAction::Promote if target.review_passed_at.is_none() => {
                update!(target {
                    review_passed_at: laravel::now(),
                })
                .await?;
                true
            }
            ModerationAction::Demote if target.review_passed_at.is_some() => {
                update!(target {
                    review_passed_at: None,
                })
                .await?;
                true
            }
            _ => false,
        };
        let username = target.username.unwrap_or_default();
        Ok(if changed {
            Moderated::Changed(username)
        } else {
            Moderated::Unchanged(username)
        })
    })
    .await
}
