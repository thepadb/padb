use std::net::Ipv6Addr;

use app::models::{ApiKey, User};
use laravel::model::create;
use laravel::str;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[tokio::test]
async fn public_api_shares_a_configured_allowance_across_routes_for_each_ip() {
    let app = app::testing::configure()
        .with_env("API_REQUESTS_PER_MINUTE", "2")
        .create();
    let client = [192, 0, 2, 1];

    app.get("/api/v1/health")
        .with_ip(client)
        .await
        .assert_ok()
        .assert_header("X-RateLimit-Limit", "2")
        .assert_header("X-RateLimit-Remaining", "1");
    app.get("/api/v1/missing")
        .with_ip(client)
        .await
        .assert_not_found()
        .assert_header("X-RateLimit-Limit", "2")
        .assert_header("X-RateLimit-Remaining", "0");

    let rejected = app.get("/api/v1/health").with_ip(client).await;
    rejected
        .assert_status(429)
        .assert_header("X-RateLimit-Limit", "2")
        .assert_header("X-RateLimit-Remaining", "0")
        .assert_exact_json(serde_json::json!({"error": "Too Many Requests"}));
    let retry_after: u64 = rejected.header("Retry-After").unwrap().parse().unwrap();
    assert!((1..=60).contains(&retry_after));

    app.get("/api/v1/health")
        .with_ip([192, 0, 2, 2])
        .await
        .assert_ok()
        .assert_header("X-RateLimit-Remaining", "1");
}

#[tokio::test]
async fn cross_origin_clients_can_read_a_rate_limited_response() {
    let app = one_request_per_minute();
    let origin = "https://client.example";

    app.get("/api/v1/health")
        .header("Origin", origin)
        .await
        .assert_ok()
        .assert_header("Access-Control-Allow-Origin", "*");
    app.get("/api/v1/health")
        .header("Origin", origin)
        .await
        .assert_status(429)
        .assert_header("Access-Control-Allow-Origin", "*");
}

#[tokio::test]
async fn cross_origin_clients_can_read_api_quota_headers() {
    let app = one_request_per_minute();
    let origin = "https://client.example";

    let allowed = app.get("/api/v1/health").header("Origin", origin).await;
    allowed.assert_ok();
    let rejected = app.get("/api/v1/health").header("Origin", origin).await;
    rejected
        .assert_status(429)
        .assert_header_present("Retry-After")
        .assert_header_present("X-RateLimit-Reset");

    for response in [allowed, rejected] {
        let exposed = response
            .header("Access-Control-Expose-Headers")
            .expect("cross-origin API responses must expose quota headers");
        for name in [
            "X-RateLimit-Limit",
            "X-RateLimit-Remaining",
            "X-RateLimit-Reset",
            "Retry-After",
        ] {
            assert!(
                exposed
                    .split(',')
                    .any(|header| header.trim().eq_ignore_ascii_case(name)),
                "{name} is not exposed in {exposed:?}"
            );
        }
    }
}

#[tokio::test]
async fn unsupported_public_api_methods_also_report_the_allowance() {
    let app = app::testing::configure()
        .with_env("API_REQUESTS_PER_MINUTE", "1")
        .create();

    app.post("/api/v1/health")
        .await
        .assert_status(405)
        .assert_header("X-RateLimit-Limit", "1")
        .assert_header("X-RateLimit-Remaining", "0");
    app.get("/api/v1/health").await.assert_status(429);
}

#[tokio::test]
async fn only_a_trusted_proxy_can_supply_the_client_ip() {
    let app = app::testing::configure()
        .with_envs([
            ("API_REQUESTS_PER_MINUTE", "1"),
            ("TRUSTED_PROXIES", "192.0.2.0/24"),
        ])
        .create();
    for (peer, client, expected) in [
        ([192, 0, 2, 1], "203.0.113.1", 200),
        ([192, 0, 2, 2], "203.0.113.1", 429),
        ([192, 0, 2, 1], "203.0.113.2", 200),
        ([198, 51, 100, 1], "203.0.113.1", 200),
        ([198, 51, 100, 1], "203.0.113.2", 429),
    ] {
        app.get("/api/v1/health")
            .with_ip(peer)
            .header("X-Forwarded-For", client)
            .await
            .assert_status(expected);
    }
}

#[tokio::test]
async fn ipv6_addresses_share_an_allowance_within_the_same_64() {
    let app = app::testing::configure()
        .with_env("API_REQUESTS_PER_MINUTE", "1")
        .create();
    for (ip, expected) in [
        ("2001:db8:0:1::1", 200),
        ("2001:db8:0:1:ffff::2", 429),
        ("2001:db8:0:2::1", 200),
    ] {
        app.get("/api/v1/health")
            .with_ip(ip.parse::<Ipv6Addr>().unwrap())
            .await
            .assert_status(expected);
    }
}

#[laravel::test]
async fn public_api_defaults_to_sixty_requests_per_minute(app: Application) {
    app.get("/api/v1/health")
        .await
        .assert_ok()
        .assert_header("X-RateLimit-Limit", "60")
        .assert_header("X-RateLimit-Remaining", "59");
}

fn one_request_per_minute() -> Application {
    app::testing::configure()
        .with_env("API_REQUESTS_PER_MINUTE", "1")
        .create()
}

#[laravel::test(app = one_request_per_minute)]
async fn website_reads_and_forms_do_not_use_the_public_api_allowance(app: Application) {
    app.get("/api/v1/health").await.assert_ok();
    app.get("/api/v1/health").await.assert_status(429);

    for path in ["/parks", "/browse/destinations"] {
        app.get(path)
            .await
            .assert_ok()
            .assert_header_missing("X-RateLimit-Limit");
    }
    app.get("/browse/pages/parks?country=GB-ENG&limit=1")
        .await
        .assert_ok()
        .assert_header_missing("X-RateLimit-Limit")
        .assert_exact_json(serde_json::json!({"parks": [], "next": null}));
    app.get("/contributors/system/revisions?limit=1")
        .await
        .assert_ok()
        .assert_header_missing("X-RateLimit-Limit")
        .assert_exact_json(serde_json::json!({"revisions": [], "next": null}));
    app.post("/sign-in")
        .json(serde_json::json!({"email": "unknown@example.com", "password": "incorrect"}))
        .await
        .assert_unprocessable();
}

async fn contributor(username: &str) -> laravel::Result<User> {
    create!(User {
        public_id: str::uuid7(),
        name: "",
        email: format!("{username}@example.com"),
        username: username,
    })
    .await
}

async fn key_of(user: &User) -> laravel::Result<String> {
    Ok(ApiKey::issue(user.id, "App").await?.expect("under the cap"))
}

async fn get_with_key(app: &Application, key: &str, ip: [u8; 4]) -> TestResponse {
    app.get("/api/v1/health")
        .with_ip(ip)
        .header("Authorization", format!("Bearer {key}"))
        .await
}

fn small_limits() -> Application {
    app::testing::configure()
        .with_envs([
            ("API_REQUESTS_PER_MINUTE", "1"),
            ("API_KEY_REQUESTS_PER_MINUTE", "3"),
        ])
        .create()
}

#[laravel::test(app = small_limits)]
async fn a_contributors_keys_share_the_keyed_allowance_across_ips(
    app: Application,
) -> laravel::Result<()> {
    let user = contributor("Reader").await?;
    let first = key_of(&user).await?;
    let second = key_of(&user).await?;
    let other = key_of(&contributor("Other").await?).await?;
    let ip = [192, 0, 2, 1];

    for (key, ip, remaining) in [
        (&first, ip, "2"),
        (&second, [192, 0, 2, 2], "1"),
        (&first, [192, 0, 2, 3], "0"),
    ] {
        get_with_key(&app, key, ip)
            .await
            .assert_ok()
            .assert_header("X-RateLimit-Limit", "3")
            .assert_header("X-RateLimit-Remaining", remaining);
    }
    get_with_key(&app, &second, [192, 0, 2, 4])
        .await
        .assert_status(429)
        .assert_header("X-RateLimit-Limit", "3")
        .assert_header_present("Retry-After")
        .assert_exact_json(serde_json::json!({"error": "Too Many Requests"}));

    get_with_key(&app, &other, ip)
        .await
        .assert_ok()
        .assert_header("X-RateLimit-Remaining", "2");
    app.get("/api/v1/health")
        .with_ip(ip)
        .await
        .assert_ok()
        .assert_header("X-RateLimit-Limit", "1");
    Ok(())
}

#[laravel::test]
async fn a_key_is_limited_to_six_hundred_requests_a_minute_by_default(
    app: Application,
) -> laravel::Result<()> {
    let key = key_of(&contributor("Reader").await?).await?;
    get_with_key(&app, &key, [192, 0, 2, 1])
        .await
        .assert_ok()
        .assert_header("X-RateLimit-Limit", "600")
        .assert_header("X-RateLimit-Remaining", "599");
    Ok(())
}

#[laravel::test]
async fn unknown_revoked_and_banned_keys_are_refused(app: Application) -> laravel::Result<()> {
    let revoked = contributor("Revoked").await?;
    let revoked_key = key_of(&revoked).await?;
    ApiKey::query()
        .filter(ApiKey::user_id.eq(revoked.id))
        .update()
        .revoked_at(laravel::now())
        .await?;
    let banned = contributor("Banned").await?;
    let banned_key = key_of(&banned).await?;
    User::query()
        .filter(User::id.eq(banned.id))
        .update()
        .banned_at(laravel::now())
        .banned_by(revoked.id)
        .await?;

    for key in ["padb_unknown", &revoked_key, &banned_key] {
        get_with_key(&app, key, [192, 0, 2, 1])
            .await
            .assert_status(401)
            .assert_header("WWW-Authenticate", "Bearer")
            .assert_header("X-RateLimit-Limit", "60")
            .assert_exact_json(serde_json::json!({"error": "Unauthorized"}));
    }
    assert!(
        ApiKey::query()
            .get()
            .await?
            .into_iter()
            .all(|key| key.last_used_at.is_none())
    );
    Ok(())
}

#[laravel::test(app = small_limits)]
async fn refused_keys_use_up_the_allowance_of_their_ip(app: Application) -> laravel::Result<()> {
    let ip = [192, 0, 2, 1];
    let origin = "https://client.example";
    app.get("/api/v1/health")
        .with_ip(ip)
        .header("Origin", origin)
        .header("Authorization", "Bearer padb_unknown")
        .await
        .assert_status(401)
        .assert_header("Access-Control-Allow-Origin", "*")
        .assert_header("X-RateLimit-Remaining", "0");
    get_with_key(&app, "padb_another_guess", ip)
        .await
        .assert_status(429);
    app.get("/api/v1/health")
        .with_ip(ip)
        .await
        .assert_status(429);

    let key = key_of(&contributor("Reader").await?).await?;
    get_with_key(&app, &key, ip).await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn other_authorization_schemes_are_anonymous(app: Application) {
    app.get("/api/v1/health")
        .header("Authorization", "Basic dXNlcjpwYXNz")
        .await
        .assert_ok()
        .assert_header("X-RateLimit-Limit", "60");
}

#[laravel::test]
async fn last_used_is_updated_at_most_once_a_minute(app: Application) -> laravel::Result<()> {
    let user = contributor("Reader").await?;
    let key = key_of(&user).await?;
    let last_used = async || -> laravel::Result<Option<Timestamp>> {
        Ok(ApiKey::query()
            .filter(ApiKey::user_id.eq(user.id))
            .first()
            .await?
            .and_then(|key| key.last_used_at))
    };
    let used_at = async |at: Timestamp| -> laravel::Result<()> {
        ApiKey::query()
            .filter(ApiKey::user_id.eq(user.id))
            .update()
            .last_used_at(at)
            .await?;
        Ok(())
    };

    let before = Timestamp::from(laravel::now() - 1.seconds());
    get_with_key(&app, &key, [192, 0, 2, 1]).await.assert_ok();
    assert!(last_used().await?.is_some_and(|at| at >= before));

    used_at(Timestamp::from(laravel::now() - 30.seconds())).await?;
    let recent = last_used().await?;
    get_with_key(&app, &key, [192, 0, 2, 1]).await.assert_ok();
    assert_eq!(last_used().await?, recent);

    used_at(Timestamp::from(laravel::now() - 2.minutes())).await?;
    get_with_key(&app, &key, [192, 0, 2, 1]).await.assert_ok();
    assert!(last_used().await?.is_some_and(|at| at >= before));
    Ok(())
}
