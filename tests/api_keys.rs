use app::models::{ApiKey, User};
use laravel::hash::Password;
use laravel::model::create;
use laravel::str;
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};

const PASSWORD: &str = "a long password";
const PAGE: &str = "/settings/api-keys";
const CAP: &str = "You already have 5 active keys. Revoke one to create another.";

async fn contributor(email: &str, username: &str) -> laravel::Result<User> {
    create!(User {
        public_id: str::uuid7(),
        name: "",
        email: email,
        email_verified_at: laravel::now(),
        password: Password::from(PASSWORD),
        username: username,
        terms_accepted_at: laravel::now(),
        terms_version: "2026-12-01",
    })
    .await
}

async fn create_key(app: &Application, user: &User, name: &str) -> String {
    let response = app
        .post(PAGE)
        .acting_as(user)
        .json(serde_json::json!({ "name": name }))
        .await;
    response.assert_ok();
    response.json()["key"].as_str().unwrap().to_owned()
}

async fn keys_of(user: &User) -> laravel::Result<Vec<ApiKey>> {
    Ok(ApiKey::query()
        .filter(ApiKey::user_id.eq(user.id))
        .latest(ApiKey::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

#[laravel::test]
async fn a_new_key_is_answered_once_and_stored_only_as_a_hash_and_prefix(
    app: Application,
) -> laravel::Result<()> {
    let user = contributor("reader@example.com", "Reader").await?;
    let key = create_key(&app, &user, "  Queue times app  ").await;
    assert!(key.starts_with("padb_"));
    assert_eq!(key.len(), 45);
    let stored = keys_of(&user).await?.remove(0);
    assert_eq!(stored.name, "Queue times app");
    assert_eq!(stored.prefix, key[..12]);
    assert_eq!(stored.hash, hex::encode(Sha256::digest(key.as_bytes())));
    assert!(stored.last_used_at.is_none() && stored.revoked_at.is_none());

    let page = app.get(PAGE).acting_as(&user).await;
    page.assert_ok()
        .assert_inertia()
        .component("Accounts/ApiKeys");
    let body = page.text();
    assert!(body.contains(&stored.prefix));
    assert!(!body.contains(&key) && !body.contains(&stored.hash));
    Ok(())
}

#[laravel::test]
async fn a_name_is_required_and_at_most_60_characters(app: Application) -> laravel::Result<()> {
    let user = contributor("reader@example.com", "Reader").await?;
    for (name, message) in [
        ("   ".to_owned(), "Enter a name for the key."),
        ("a".repeat(61), "Use 60 characters or fewer."),
    ] {
        app.post(PAGE)
            .acting_as(&user)
            .json(serde_json::json!({ "name": name }))
            .await
            .assert_unprocessable()
            .assert_json_path("errors.name.0", message);
    }
    assert!(keys_of(&user).await?.is_empty());
    create_key(&app, &user, &"é".repeat(60)).await;
    Ok(())
}

#[laravel::test]
async fn a_sixth_active_key_is_refused_until_one_is_revoked(
    app: Application,
) -> laravel::Result<()> {
    let user = contributor("reader@example.com", "Reader").await?;
    let other = contributor("other@example.com", "Other").await?;
    for number in 1..=5 {
        create_key(&app, &user, &format!("Key {number}")).await;
    }
    app.post(PAGE)
        .acting_as(&user)
        .json(serde_json::json!({ "name": "Key 6" }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.limit.0", CAP);
    assert_eq!(keys_of(&user).await?.len(), 5);
    create_key(&app, &other, "Theirs").await;

    let oldest = keys_of(&user).await?.pop().unwrap();
    app.delete(format!("{PAGE}/{}", oldest.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(PAGE);
    create_key(&app, &user, "Key 6").await;
    Ok(())
}

#[laravel::test]
async fn concurrent_creates_cannot_pass_the_cap(app: Application) -> laravel::Result<()> {
    let user = contributor("reader@example.com", "Reader").await?;
    for number in 1..=4 {
        create_key(&app, &user, &format!("Key {number}")).await;
    }
    let (first, second) = tokio::join!(
        ApiKey::issue(user.id, "Key 5"),
        ApiKey::issue(user.id, "Key 6")
    );
    assert!(first?.is_some() != second?.is_some());
    assert_eq!(keys_of(&user).await?.len(), 5);
    Ok(())
}

#[laravel::test]
async fn the_page_lists_active_keys_newest_first_and_revoking_removes_one(
    app: Application,
) -> laravel::Result<()> {
    let user = contributor("reader@example.com", "Reader").await?;
    create_key(&app, &user, "Older").await;
    create_key(&app, &user, "Newer").await;
    app.get(PAGE)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("keys.0.name", "Newer")
        .equals("keys.1.name", "Older")
        .equals("keys.0.lastUsedAt", serde_json::Value::Null);

    let newer = keys_of(&user).await?.remove(0);
    ApiKey::query()
        .filter(ApiKey::id.eq(newer.id))
        .update()
        .last_used_at(newer.created_at)
        .await?;
    app.get(PAGE)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("keys.0.createdAt", newer.created_at.to_string())
        .equals("keys.0.lastUsedAt", newer.created_at.to_string())
        .equals("keys.0.prefix", newer.prefix.clone());

    let revoke = format!("{PAGE}/{}", newer.id);
    app.delete(revoke.as_str())
        .acting_as(&user)
        .await
        .assert_redirect_to(PAGE);
    assert!(ApiKey::find(newer.id).await?.unwrap().revoked_at.is_some());
    app.get(PAGE)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("keys.0.name", "Older");
    app.delete(revoke.as_str())
        .acting_as(&user)
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test]
async fn contributors_only_see_and_revoke_their_own_keys(app: Application) -> laravel::Result<()> {
    let owner = contributor("reader@example.com", "Reader").await?;
    let other = contributor("other@example.com", "Other").await?;
    create_key(&app, &owner, "Mine").await;
    let key = keys_of(&owner).await?.remove(0);

    let page = app.get(PAGE).acting_as(&other).await;
    assert!(!page.text().contains(&key.prefix));
    for id in [key.id.to_string(), "not-a-key".to_owned()] {
        app.delete(format!("{PAGE}/{id}"))
            .acting_as(&other)
            .await
            .assert_status(404);
    }
    assert!(ApiKey::find(key.id).await?.unwrap().revoked_at.is_none());
    Ok(())
}

#[laravel::test]
async fn guests_cannot_see_create_or_revoke_keys(app: Application) -> laravel::Result<()> {
    let owner = contributor("reader@example.com", "Reader").await?;
    create_key(&app, &owner, "Mine").await;
    let key = keys_of(&owner).await?.remove(0);

    app.get(PAGE)
        .await
        .assert_redirect_to("/sign-in?redirect=%2Fsettings%2Fapi-keys");
    app.post(PAGE)
        .json(serde_json::json!({ "name": "Theirs" }))
        .await
        .assert_status(401);
    app.delete(format!("{PAGE}/{}", key.id))
        .json(serde_json::json!({}))
        .await
        .assert_status(401);
    assert_eq!(keys_of(&owner).await?.len(), 1);
    assert!(ApiKey::find(key.id).await?.unwrap().revoked_at.is_none());
    Ok(())
}

#[laravel::test]
async fn an_account_still_in_onboarding_is_sent_to_finish_it(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User {
        public_id: str::uuid7(),
        name: "",
        email: "new@example.com",
        email_verified_at: laravel::now(),
    })
    .await?;
    app.post(PAGE)
        .acting_as(&user)
        .form([("name", "Early")])
        .await
        .assert_redirect_to("/welcome?redirect=%2Fsettings%2Fapi-keys");
    assert!(keys_of(&user).await?.is_empty());
    Ok(())
}

#[laravel::test]
async fn deleting_an_account_deletes_its_keys(app: Application) -> laravel::Result<()> {
    let user = contributor("reader@example.com", "Reader").await?;
    create_key(&app, &user, "Mine").await;
    let signed_in = app
        .post("/sign-in")
        .form([("email", "reader@example.com"), ("password", PASSWORD)])
        .await;
    app.post("/account/delete")
        .with_cookies_from(&signed_in)
        .await
        .assert_redirect_to("/");
    assert!(keys_of(&user).await?.is_empty());
    assert!(ApiKey::issue(user.id, "Late").await.is_err());
    Ok(())
}
