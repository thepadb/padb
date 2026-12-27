use std::net::Ipv6Addr;

use laravel::testing::prelude::*;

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
    app.get("/browse/pages/parks?country=GB&limit=1")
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
