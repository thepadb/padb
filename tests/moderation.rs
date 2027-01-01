use app::models::{Revision, Role, User};
use laravel::db;
use laravel::hash::Password;
use laravel::model::{create, update};
use laravel::str::uuid7;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const BANNED: &str = "Your account is banned from editing.";

async fn account(username: &str, role: Role, passed: bool) -> laravel::Result<User> {
    create!(User {
        public_id: uuid7(),
        name: "",
        email: format!("{username}@example.com"),
        username,
        password: Password::from("a long test password"),
        role,
        review_passed_at: passed.then(laravel::now),
        email_verified_at: laravel::now(),
        terms_accepted_at: laravel::now(),
        terms_version: "2026-12-01",
    })
    .await
}

struct Cast {
    contributor: User,
    trusted: User,
    moderator: User,
    other_moderator: User,
    admin: User,
    other_admin: User,
}

async fn cast() -> laravel::Result<Cast> {
    Ok(Cast {
        contributor: account("Newcomer", Role::Contributor, false).await?,
        trusted: account("Trusted", Role::TrustedContributor, true).await?,
        moderator: account("Moderator", Role::Moderator, true).await?,
        other_moderator: account("Moderator2", Role::Moderator, true).await?,
        admin: account("Admin", Role::Admin, true).await?,
        other_admin: account("Admin2", Role::Admin, true).await?,
    })
}

async fn reload(user: &User) -> laravel::Result<User> {
    Ok(User::find(user.id).await?.unwrap())
}

fn iso(when: laravel::time::Timestamp) -> String {
    format!("{}Z", &when.to_string()[..19])
}

// `acting_as` keeps the account as given, where a real request reads it afresh
async fn fresh(user: &User) -> User {
    reload(user).await.unwrap()
}

async fn moderate(app: &Application, actor: &User, action: &str, username: &str) -> TestResponse {
    app.post(format!("/contributors/{username}/{action}"))
        .acting_as(&fresh(actor).await)
        .await
}

async fn set_role(app: &Application, actor: &User, username: &str, role: &str) -> TestResponse {
    app.post(format!("/contributors/{username}/role"))
        .acting_as(&fresh(actor).await)
        .form([("role", role)])
        .await
}

async fn create_park(app: &Application, author: &User) -> TestResponse {
    app.post("/parks")
        .acting_as(&fresh(author).await)
        .form([("name", "Banned Park"), ("country", "GB-ENG")])
        .await
}

async fn latest(author: &User) -> laravel::Result<Option<Revision>> {
    Revision::query()
        .filter(Revision::contributor_id.eq(author.id))
        .order_by(Revision::id.desc())
        .first()
        .await
}

async fn moderation_of(app: &Application, viewer: &User, username: &str) -> Value {
    app.get(format!("/contributors/{username}"))
        .acting_as(&fresh(viewer).await)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Contributors/Show")
        .prop("moderation")
        .cloned()
        .unwrap_or(Value::Null)
}

#[laravel::test]
async fn a_moderators_ban_refuses_the_next_save_until_unbanned(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    moderate(&app, &cast.moderator, "ban", "newcomer")
        .await
        .assert_redirect();
    create_park(&app, &cast.contributor)
        .await
        .assert_invalid(&["save"]);
    assert!(latest(&cast.contributor).await?.is_none());
    moderate(&app, &cast.moderator, "unban", "Newcomer")
        .await
        .assert_redirect();
    create_park(&app, &cast.contributor)
        .await
        .assert_redirect_to("/settings?created=pending#your-revisions");
    assert!(latest(&cast.contributor).await?.is_some());
    Ok(())
}

#[laravel::test]
async fn a_banned_save_says_why(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    moderate(&app, &cast.moderator, "ban", "Newcomer").await;
    app.post("/parks")
        .acting_as(&fresh(&cast.contributor).await)
        .json(json!({ "name": "Banned Park", "country": "GB-ENG" }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.save.0", BANNED);
    Ok(())
}

#[laravel::test]
async fn a_moderator_bans_only_contributors_and_trusted_contributors(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    for target in ["Newcomer", "Trusted"] {
        moderate(&app, &cast.moderator, "ban", target)
            .await
            .assert_redirect();
    }
    for target in ["Moderator2", "Admin"] {
        moderate(&app, &cast.moderator, "ban", target)
            .await
            .assert_forbidden();
    }
    assert!(reload(&cast.trusted).await?.banned_at.is_some());
    assert!(reload(&cast.other_moderator).await?.banned_at.is_none());
    assert!(reload(&cast.admin).await?.banned_at.is_none());
    Ok(())
}

#[laravel::test]
async fn an_admin_bans_anyone_but_themselves(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    for target in ["Newcomer", "Trusted", "Moderator", "Admin2"] {
        moderate(&app, &cast.admin, "ban", target)
            .await
            .assert_redirect();
    }
    assert!(reload(&cast.other_admin).await?.banned_at.is_some());
    moderate(&app, &cast.admin, "ban", "Admin")
        .await
        .assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn nobody_bans_or_unbans_themselves(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    for (actor, username) in [(&cast.moderator, "Moderator"), (&cast.admin, "admin")] {
        for action in ["ban", "unban"] {
            moderate(&app, actor, action, username)
                .await
                .assert_forbidden();
        }
    }
    assert!(reload(&cast.admin).await?.banned_at.is_none());
    Ok(())
}

#[laravel::test]
async fn only_moderators_and_admins_ban_or_unban(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    for actor in [&cast.contributor, &cast.trusted] {
        for action in ["ban", "unban"] {
            moderate(&app, actor, action, "Moderator")
                .await
                .assert_forbidden();
        }
    }
    app.post("/contributors/Newcomer/ban")
        .json(json!({}))
        .await
        .assert_unauthorized();
    assert!(reload(&cast.contributor).await?.banned_at.is_none());
    Ok(())
}

#[laravel::test]
async fn a_banned_moderator_or_admin_bans_no_one(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    moderate(&app, &cast.admin, "ban", "Moderator").await;
    moderate(&app, &cast.other_admin, "ban", "Admin").await;
    for actor in [&cast.moderator, &cast.admin] {
        for action in ["ban", "unban", "promote", "demote"] {
            moderate(&app, actor, action, "Trusted")
                .await
                .assert_forbidden();
        }
    }
    set_role(&app, &cast.admin, "Trusted", "moderator")
        .await
        .assert_forbidden();
    let trusted = reload(&cast.trusted).await?;
    assert!(trusted.banned_at.is_none());
    assert_eq!(trusted.role, Role::TrustedContributor);
    assert!(trusted.review_passed_at.is_some());
    Ok(())
}

#[laravel::test]
async fn banning_again_or_unbanning_the_unbanned_changes_nothing(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    moderate(&app, &cast.moderator, "unban", "Newcomer")
        .await
        .assert_redirect();
    assert!(reload(&cast.contributor).await?.banned_at.is_none());
    moderate(&app, &cast.moderator, "ban", "Newcomer").await;
    let first = reload(&cast.contributor).await?;
    moderate(&app, &cast.admin, "ban", "Newcomer")
        .await
        .assert_redirect();
    let again = reload(&cast.contributor).await?;
    assert_eq!(again.banned_at, first.banned_at);
    assert_eq!(again.banned_by, Some(cast.moderator.id));
    moderate(&app, &cast.admin, "unban", "Newcomer").await;
    let unbanned = reload(&cast.contributor).await?;
    assert_eq!((unbanned.banned_at, unbanned.banned_by), (None, None));
    Ok(())
}

#[laravel::test]
async fn banning_no_one_is_not_found(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    for action in ["ban", "unban", "promote", "demote"] {
        for username in ["nobody", "system"] {
            moderate(&app, &cast.admin, action, username)
                .await
                .assert_not_found();
        }
    }
    set_role(&app, &cast.admin, "nobody", "moderator")
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn moderators_and_admins_read_who_banned_an_account_and_when(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    let before = moderation_of(&app, &cast.admin, "Newcomer").await;
    assert_eq!(before["banned_at"], Value::Null);
    assert_eq!(before["banned_by"], Value::Null);
    moderate(&app, &cast.moderator, "ban", "Newcomer").await;
    let banned_at = reload(&cast.contributor).await?.banned_at.unwrap();
    for viewer in [&cast.moderator, &cast.admin] {
        let moderation = moderation_of(&app, viewer, "newcomer").await;
        assert_eq!(moderation["banned_at"], iso(banned_at));
        assert_eq!(moderation["banned_by"], "Moderator");
    }
    Ok(())
}

#[laravel::test]
async fn moderation_says_whether_you_may_ban_them(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    for (viewer, target, may) in [
        (&cast.moderator, "Newcomer", true),
        (&cast.moderator, "Trusted", true),
        (&cast.moderator, "Moderator2", false),
        (&cast.moderator, "Admin", false),
        (&cast.moderator, "Moderator", false),
        (&cast.admin, "Admin2", true),
        (&cast.admin, "Admin", false),
    ] {
        let moderation = moderation_of(&app, viewer, target).await;
        assert_eq!(moderation["can_ban"], may, "{:?} on {target}", viewer.role);
    }
    Ok(())
}

#[laravel::test]
async fn only_moderators_and_admins_read_moderation(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    moderate(&app, &cast.moderator, "ban", "Newcomer").await;
    set_role(&app, &cast.admin, "Trusted", "contributor").await;
    for viewer in [&cast.contributor, &cast.trusted] {
        for target in ["Newcomer", "Trusted"] {
            assert_eq!(moderation_of(&app, viewer, target).await, Value::Null);
        }
    }
    moderate(&app, &cast.other_admin, "ban", "Moderator").await;
    assert_eq!(
        moderation_of(&app, &cast.moderator, "Newcomer").await,
        Value::Null
    );
    app.get("/contributors/Newcomer")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("moderation", Value::Null)
        .has_count("contributor", 3)
        .equals("contributor.username", "Newcomer")
        .equals("contributor.role", "contributor");
    Ok(())
}

#[laravel::test]
async fn the_public_router_neither_bans_nor_says_who_is_banned(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    moderate(&app, &cast.moderator, "ban", "Newcomer").await;
    set_role(&app, &cast.admin, "Trusted", "moderator").await;
    for target in ["Newcomer", "Trusted"] {
        let body = app
            .get(format!("/api/v1/contributors/{target}"))
            .await
            .assert_ok()
            .json();
        let text = body.to_string();
        for hidden in ["banned", "role_changed", "Moderator\""] {
            assert!(!text.contains(hidden), "{target}: {text}");
        }
    }
    for path in [
        "/api/v1/contributors/Newcomer/ban",
        "/api/v1/contributors/Newcomer/unban",
        "/api/v1/contributors/Newcomer/role",
        "/api/v1/contributors/Newcomer/promote",
        "/api/v1/contributors/Newcomer/demote",
    ] {
        let status = app.post(path).json(json!({})).await.status();
        assert!(status == 404 || status == 405, "{path}: {status}");
    }
    assert!(reload(&cast.contributor).await?.banned_by == Some(cast.moderator.id));
    Ok(())
}

#[laravel::test]
async fn a_ban_always_says_who_made_it(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    let id = cast.contributor.id;
    let lone_ban = db::query!("UPDATE users SET banned_at = now() WHERE id = {id}")
        .statement()
        .await;
    assert!(lone_ban.is_err());
    let lone_change = db::query!("UPDATE users SET role_changed_at = now() WHERE id = {id}")
        .statement()
        .await;
    assert!(lone_change.is_err());
    let _ = app;
    Ok(())
}

#[laravel::test]
async fn a_banned_contributor_cannot_rename(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    moderate(&app, &cast.moderator, "ban", "Newcomer").await;
    app.post("/settings/username")
        .acting_as(&fresh(&cast.contributor).await)
        .form([("username", "Renamed")])
        .await
        .assert_invalid(&["username"]);
    assert_eq!(
        reload(&cast.contributor).await?.username.as_deref(),
        Some("Newcomer")
    );
    Ok(())
}

#[laravel::test]
async fn a_banned_contributor_cannot_accept_terms(app: Application) -> laravel::Result<()> {
    let mut contributor = account("Stale", Role::Contributor, true).await?;
    update!(contributor {
        terms_version: "2026-01-01"
    })
    .await?;
    let moderator = account("Moderator", Role::Moderator, true).await?;
    moderate(&app, &moderator, "ban", "Stale").await;
    let current = app
        .get("/accept-terms")
        .acting_as(&contributor)
        .await
        .assert_inertia()
        .prop("termsVersion")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    app.post("/accept-terms")
        .acting_as(&fresh(&contributor).await)
        .form([("terms_version", current.as_str())])
        .await
        .assert_invalid(&["terms_version"]);
    assert_eq!(
        reload(&contributor).await?.terms_version.as_deref(),
        Some("2026-01-01")
    );
    Ok(())
}

#[laravel::test]
async fn a_banned_reviewer_reviews_nothing(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    create_park(&app, &cast.contributor).await;
    let pending = latest(&cast.contributor).await?.unwrap();
    moderate(&app, &cast.admin, "ban", "Moderator").await;
    for action in ["accept", "reject"] {
        app.post(format!("/revisions/{}/{action}", pending.id))
            .acting_as(&fresh(&cast.moderator).await)
            .form([("reason", "No")])
            .await
            .assert_forbidden();
    }
    assert_eq!(
        Revision::find(pending.id).await?.unwrap().state,
        pending.state
    );
    Ok(())
}

#[laravel::test]
async fn a_banned_admin_is_refused(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    create_park(&app, &cast.trusted).await;
    let park = latest(&cast.trusted).await?.unwrap().record_id;
    moderate(&app, &cast.other_admin, "ban", "Admin").await;
    app.command(&format!("delete-park {park} --as Admin"))
        .await
        .assert_failed();
    app.get(format!("/api/v1/parks/{park}")).await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn an_admin_changes_anyones_role_recording_who_and_when(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    for (target, role, expected) in [
        ("Newcomer", "trusted_contributor", Role::TrustedContributor),
        ("Trusted", "moderator", Role::Moderator),
        ("Moderator", "admin", Role::Admin),
        ("Admin2", "contributor", Role::Contributor),
    ] {
        set_role(&app, &cast.admin, target, role)
            .await
            .assert_redirect();
        let changed = User::query()
            .filter(User::username.eq(target))
            .first()
            .await?
            .unwrap();
        assert_eq!(changed.role, expected, "{target}");
        assert!(changed.role_changed_at.is_some());
        assert_eq!(changed.role_changed_by, Some(cast.admin.id));
    }
    Ok(())
}

#[laravel::test]
async fn contributors_cannot_change_roles(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    for actor in [&cast.contributor, &cast.trusted] {
        set_role(&app, actor, "Newcomer", "trusted_contributor")
            .await
            .assert_forbidden();
    }
    let unchanged = reload(&cast.contributor).await?;
    assert_eq!(unchanged.role, Role::Contributor);
    assert!(unchanged.role_changed_at.is_none());
    Ok(())
}

#[laravel::test]
async fn a_moderator_grants_and_takes_away_trusted_contributor(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    for (role, expected) in [
        ("trusted_contributor", Role::TrustedContributor),
        ("contributor", Role::Contributor),
    ] {
        set_role(&app, &cast.moderator, "Newcomer", role)
            .await
            .assert_redirect();
        assert_eq!(reload(&cast.contributor).await?.role, expected);
    }
    for (target, role) in [
        ("Newcomer", "moderator"),
        ("Newcomer", "admin"),
        ("Moderator", "contributor"),
        ("Admin", "trusted_contributor"),
    ] {
        set_role(&app, &cast.moderator, target, role)
            .await
            .assert_forbidden();
    }
    Ok(())
}

#[laravel::test]
async fn nobody_changes_their_own_role(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    set_role(&app, &cast.admin, "Admin", "contributor")
        .await
        .assert_forbidden();
    assert_eq!(reload(&cast.admin).await?.role, Role::Admin);
    Ok(())
}

#[laravel::test]
async fn an_unknown_role_is_a_bad_request(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    for role in ["overlord", "", "Admin"] {
        set_role(&app, &cast.admin, "Newcomer", role)
            .await
            .assert_bad_request();
    }
    assert_eq!(reload(&cast.contributor).await?.role, Role::Contributor);
    Ok(())
}

#[laravel::test]
async fn setting_the_role_they_have_changes_nothing(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    set_role(&app, &cast.admin, "Trusted", "trusted_contributor")
        .await
        .assert_redirect();
    assert!(reload(&cast.trusted).await?.role_changed_at.is_none());
    set_role(&app, &cast.other_admin, "Trusted", "moderator").await;
    let first = reload(&cast.trusted).await?;
    set_role(&app, &cast.admin, "Trusted", "moderator").await;
    let again = reload(&cast.trusted).await?;
    assert_eq!(again.role_changed_at, first.role_changed_at);
    assert_eq!(again.role_changed_by, Some(cast.other_admin.id));
    Ok(())
}

#[laravel::test]
async fn a_new_role_takes_effect_on_the_next_request(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    moderate(&app, &cast.trusted, "ban", "Newcomer")
        .await
        .assert_forbidden();
    set_role(&app, &cast.admin, "Trusted", "moderator").await;
    moderate(&app, &cast.trusted, "ban", "Newcomer")
        .await
        .assert_redirect();
    set_role(&app, &cast.admin, "Trusted", "trusted_contributor").await;
    moderate(&app, &cast.trusted, "unban", "Newcomer")
        .await
        .assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn moderation_says_who_last_changed_a_role_and_when(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    assert_eq!(
        moderation_of(&app, &cast.moderator, "Trusted").await["role_changed_at"],
        Value::Null
    );
    set_role(&app, &cast.admin, "Trusted", "contributor").await;
    let changed_at = reload(&cast.trusted).await?.role_changed_at.unwrap();
    for viewer in [&cast.moderator, &cast.other_admin] {
        let moderation = moderation_of(&app, viewer, "Trusted").await;
        assert_eq!(moderation["role_changed_at"], iso(changed_at));
        assert_eq!(moderation["role_changed_by"], "Admin");
    }
    Ok(())
}

#[laravel::test]
async fn moderation_says_whether_you_may_change_their_role(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    let limited = serde_json::json!(["contributor", "trusted_contributor"]);
    let all = serde_json::json!(["contributor", "trusted_contributor", "moderator", "admin"]);
    let none = serde_json::json!([]);
    for (viewer, target, options) in [
        (&cast.moderator, "Newcomer", &limited),
        (&cast.moderator, "Moderator", &none),
        (&cast.moderator, "Admin", &none),
        (&cast.admin, "Newcomer", &all),
        (&cast.admin, "Admin2", &all),
        (&cast.admin, "Admin", &none),
    ] {
        assert_eq!(
            &moderation_of(&app, viewer, target).await["role_options"],
            options,
            "{target}"
        );
    }
    Ok(())
}

#[laravel::test]
async fn a_moderator_or_admin_promotes_a_contributor_whose_pending_revisions_stay_pending(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    create_park(&app, &cast.contributor).await;
    let pending = latest(&cast.contributor).await?.unwrap();
    moderate(&app, &cast.moderator, "promote", "Newcomer")
        .await
        .assert_redirect();
    assert!(reload(&cast.contributor).await?.review_passed_at.is_some());
    assert_eq!(
        Revision::find(pending.id).await?.unwrap().state,
        pending.state
    );
    app.get("/review")
        .acting_as(&fresh(&cast.admin).await)
        .await
        .assert_inertia()
        .equals("revisions.0.author_in_review", false);
    app.post("/parks")
        .acting_as(&fresh(&cast.contributor).await)
        .form([("name", "Live Park"), ("country", "GB-ENG")])
        .await
        .assert_redirect();
    let live = latest(&cast.contributor).await?.unwrap();
    app.get(format!("/api/v1/parks/{}", live.record_id))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn promoting_again_keeps_when_they_first_passed(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    moderate(&app, &cast.moderator, "promote", "Newcomer").await;
    let first = reload(&cast.contributor).await?.review_passed_at;
    assert!(first.is_some());
    moderate(&app, &cast.admin, "promote", "Newcomer")
        .await
        .assert_redirect();
    assert_eq!(reload(&cast.contributor).await?.review_passed_at, first);
    Ok(())
}

#[laravel::test]
async fn a_moderator_or_admin_demotes_a_contributor(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    for (demoter, target) in [(&cast.moderator, "Trusted"), (&cast.admin, "Moderator2")] {
        moderate(&app, demoter, "demote", target)
            .await
            .assert_redirect();
        let demoted = User::query()
            .filter(User::username.eq(target))
            .first()
            .await?
            .unwrap();
        assert!(demoted.review_passed_at.is_none(), "{target}");
    }
    create_park(&app, &cast.trusted)
        .await
        .assert_redirect_to("/settings?created=pending#your-revisions");
    Ok(())
}

fn low_threshold() -> Application {
    app::testing::configure()
        .with_env("REVIEW_THRESHOLD", "1")
        .create()
}

#[laravel::test(app = low_threshold)]
async fn a_demoted_contributor_passes_again_on_reaching_the_threshold(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    moderate(&app, &cast.moderator, "demote", "Trusted").await;
    create_park(&app, &cast.trusted)
        .await
        .assert_redirect_to("/settings?created=pending#your-revisions");
    assert!(reload(&cast.trusted).await?.review_passed_at.is_none());
    let pending = latest(&cast.trusted).await?.unwrap();
    app.post(format!("/revisions/{}/accept", pending.id))
        .acting_as(&fresh(&cast.admin).await)
        .await
        .assert_redirect();
    assert!(reload(&cast.trusted).await?.review_passed_at.is_some());
    Ok(())
}

#[laravel::test]
async fn only_moderators_and_admins_promote_or_demote(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    for action in ["promote", "demote"] {
        for actor in [&cast.contributor, &cast.trusted] {
            moderate(&app, actor, action, "Newcomer")
                .await
                .assert_forbidden();
        }
        moderate(&app, &cast.moderator, action, "Moderator")
            .await
            .assert_forbidden();
        app.post(format!("/contributors/Newcomer/{action}"))
            .json(json!({}))
            .await
            .assert_unauthorized();
    }
    assert!(reload(&cast.contributor).await?.review_passed_at.is_none());
    assert!(reload(&cast.moderator).await?.review_passed_at.is_some());
    Ok(())
}

#[laravel::test]
async fn moderation_says_whether_a_contributor_is_in_review(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    let moderation = moderation_of(&app, &cast.moderator, "Newcomer").await;
    assert_eq!(moderation["in_review"], true);
    assert_eq!(moderation["can_change_standing"], true);
    moderate(&app, &cast.moderator, "promote", "Newcomer").await;
    assert_eq!(
        moderation_of(&app, &cast.moderator, "Newcomer").await["in_review"],
        false
    );
    assert_eq!(
        moderation_of(&app, &cast.moderator, "Moderator").await["can_change_standing"],
        false
    );
    Ok(())
}

#[laravel::test]
async fn review_offers_promote_on_pending_and_demote_on_recent_but_never_your_own(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    create_park(&app, &cast.contributor).await;
    create_park(&app, &cast.moderator).await;
    let pending = app
        .get("/review")
        .acting_as(&fresh(&cast.moderator).await)
        .await
        .assert_inertia()
        .prop("revisions")
        .cloned()
        .unwrap_or(Value::Null);
    for item in pending.as_array().unwrap() {
        let own = item["author"] == "Moderator";
        assert_eq!(item["can_promote"], !own && item["author"] == "Newcomer");
        assert_eq!(item["can_demote"], false);
    }
    app.get("/review")
        .acting_as(&fresh(&cast.trusted).await)
        .await
        .assert_inertia()
        .equals("revisions.0.can_promote", false);
    let creation = latest(&cast.contributor).await?.unwrap();
    app.post(format!("/revisions/{}/accept", creation.id))
        .acting_as(&fresh(&cast.admin).await)
        .await
        .assert_redirect();
    moderate(&app, &cast.admin, "promote", "Newcomer").await;
    app.get("/review?tab=recent")
        .acting_as(&fresh(&cast.moderator).await)
        .await
        .assert_inertia()
        .equals("revisions.0.author", "Newcomer")
        .equals("revisions.0.can_demote", true)
        .equals("revisions.0.can_promote", false);
    app.get("/review?tab=recent")
        .acting_as(&fresh(&cast.contributor).await)
        .await
        .assert_forbidden();
    let mut gone = reload(&cast.contributor).await?;
    update!(gone { email: None }).await?;
    app.get("/review?tab=recent")
        .acting_as(&fresh(&cast.moderator).await)
        .await
        .assert_inertia()
        .equals("revisions.0.author", "Newcomer")
        .equals("revisions.0.can_demote", false);
    Ok(())
}

#[laravel::test]
async fn the_command_line_can_change_roles_as_a_moderator(app: Application) -> laravel::Result<()> {
    let cast = cast().await?;
    app.command("set-role Newcomer trusted_contributor --as Moderator")
        .await
        .assert_successful();
    let changed = reload(&cast.contributor).await?;
    assert_eq!(changed.role, Role::TrustedContributor);
    assert_eq!(changed.role_changed_by, Some(cast.moderator.id));
    app.command("set-role Newcomer admin --as Moderator")
        .await
        .assert_failed();
    assert_eq!(
        reload(&cast.contributor).await?.role,
        Role::TrustedContributor
    );
    Ok(())
}

#[laravel::test]
async fn the_command_line_moderates_as_the_system_contributor(
    app: Application,
) -> laravel::Result<()> {
    let cast = cast().await?;
    let system = User::query()
        .filter(User::username.eq("system"))
        .first()
        .await?
        .unwrap();
    app.command("set-role Newcomer moderator")
        .await
        .assert_successful()
        .assert_output_contains("Newcomer is now moderator");
    let changed = reload(&cast.contributor).await?;
    assert_eq!(changed.role, Role::Moderator);
    assert_eq!(changed.role_changed_by, Some(system.id));
    app.command("set-role Newcomer moderator")
        .await
        .assert_successful()
        .assert_output_contains("already");
    assert_eq!(
        reload(&cast.contributor).await?.role_changed_at,
        changed.role_changed_at
    );
    app.command("set-role Newcomer overlord")
        .await
        .assert_failed()
        .assert_error_output_contains("contributor, trusted_contributor, moderator, admin");
    app.command("ban Newcomer").await.assert_successful();
    let banned = reload(&cast.contributor).await?;
    assert_eq!(banned.banned_by, Some(system.id));
    moderate(&app, &cast.admin, "unban", "Newcomer").await;
    moderate(&app, &cast.admin, "ban", "Newcomer").await;
    app.command("ban Newcomer").await.assert_successful();
    assert_eq!(
        reload(&cast.contributor).await?.banned_by,
        Some(cast.admin.id)
    );
    app.command("unban Newcomer").await.assert_successful();
    assert!(reload(&cast.contributor).await?.banned_at.is_none());
    app.command("demote Trusted").await.assert_successful();
    assert!(reload(&cast.trusted).await?.review_passed_at.is_none());
    app.command("promote Trusted").await.assert_successful();
    assert!(reload(&cast.trusted).await?.review_passed_at.is_some());
    for command in [
        "ban nobody",
        "unban nobody",
        "promote nobody",
        "demote nobody",
        "set-role nobody admin",
    ] {
        app.command(command)
            .await
            .assert_failed()
            .assert_error_output_contains("nobody");
    }
    Ok(())
}
