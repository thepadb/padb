//! Serves the public and internal routers on separate ports. See ADR 0014
//!
//! `padb-api openapi public` or `padb-api openapi internal` prints that OpenAPI document instead, for generating clients.
//! `padb-api system ...` saves the JSON on standard input as the system Contributor, for imports and seeding (`padb_api::system`).
//! `padb-api admin ...` sets a Contributor's role, bans or unbans them, or Deletes a Park (`padb_api::admin`).

use std::env;
use std::io::Read;
use std::net::SocketAddr;

use sqlx::PgPool;
use tokio::net::TcpListener;

/// Reads a socket address from `variable`, falling back to `default` when it is unset.
fn socket_addr_from_env(variable: &str, default: &str) -> Result<SocketAddr, String> {
    let value = env::var(variable).unwrap_or_else(|_| default.to_owned());
    value
        .parse()
        .map_err(|error| format!("{variable} is not a socket address ({value}): {error}"))
}

/// Reads `variable`, falling back to `default`, the local development value, when it is unset.
fn setting(variable: &str, default: &str) -> String {
    env::var(variable).unwrap_or_else(|_| default.to_owned())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if let [command, which] = args.as_slice()
        && command == "openapi"
    {
        // Printed, never served: the internal document stays off both ports. See ADR 0014
        let spec = match which.as_str() {
            "public" => padb_api::public_openapi(),
            "internal" => padb_api::internal_openapi(),
            _ => {
                return Err(format!(
                    "no OpenAPI document called {which:?}; use public or internal"
                )
                .into());
            }
        };
        println!("{}", serde_json::to_string_pretty(&spec)?);
        return Ok(());
    }

    if let [command, rest @ ..] = args.as_slice()
        && command == "system"
    {
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input)?;
        // Not migrated: the API applies migrations as it starts (ADR 0017), so run it once before importing
        let db = PgPool::connect(&database_url()?).await?;
        println!("{}", padb_api::system::run(&db, rest, &input).await?);
        return Ok(());
    }

    if let [command, rest @ ..] = args.as_slice()
        && command == "admin"
    {
        // Not migrated, as for `system`
        let db = PgPool::connect(&database_url()?).await?;
        // Printed as is: an error returned from `main` is printed quoted and escaped
        match padb_api::admin::run(&db, rest).await {
            Ok(said) => println!("{said}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }

    // Better Auth's JWT plugin, in the website. See ADR 0013
    let tokens = padb_api::TokenCheck::new(
        padb_api::Keys::Fetched(setting(
            "AUTH_JWKS_URL",
            "http://localhost:3100/api/auth/jwks",
        )),
        &setting("AUTH_ISSUER", "http://localhost:3100"),
        &setting("AUTH_AUDIENCE", padb_api::INTERNAL_API_AUDIENCE),
    );
    let config = padb_api::InternalConfig {
        tokens,
        terms_version: padb_api::CURRENT_TERMS_VERSION.to_owned(),
        review_threshold: review_threshold()?,
    };

    let db = connect().await?;

    // Public listens everywhere; internal stays on this machine unless pointed at the private network.
    let public = TcpListener::bind(socket_addr_from_env("PUBLIC_ADDR", "0.0.0.0:3000")?).await?;
    let internal =
        TcpListener::bind(socket_addr_from_env("INTERNAL_ADDR", "127.0.0.1:3001")?).await?;
    println!(
        "public API on http://{}, internal API on http://{}",
        public.local_addr()?,
        internal.local_addr()?
    );

    tokio::try_join!(
        axum::serve(public, padb_api::public_router(db.clone())).with_graceful_shutdown(shutdown()),
        axum::serve(internal, padb_api::internal_router(db, config))
            .with_graceful_shutdown(shutdown()),
    )?;
    Ok(())
}

/// `REVIEW_THRESHOLD`, a whole number of at least 1, or the default when it is unset. See ADR 0013
fn review_threshold() -> Result<i64, String> {
    match env::var("REVIEW_THRESHOLD") {
        Err(_) => Ok(padb_api::DEFAULT_REVIEW_THRESHOLD),
        Ok(value) => value
            .parse()
            .ok()
            .filter(|threshold| *threshold >= 1)
            .ok_or_else(|| {
                format!("REVIEW_THRESHOLD is not a whole number of at least 1 ({value})")
            }),
    }
}

fn database_url() -> Result<String, &'static str> {
    env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is not set")
}

/// The database at `DATABASE_URL`, migrated.
async fn connect() -> Result<PgPool, Box<dyn std::error::Error>> {
    let db = PgPool::connect(&database_url()?).await?;
    // See ADR 0017
    sqlx::migrate!("./migrations").run(&db).await?;
    Ok(db)
}

/// Resolves on Ctrl+C, or on SIGTERM, which is how `docker stop` asks a container to finish.
async fn shutdown() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("Ctrl+C handler installs");
    };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("SIGTERM handler installs")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
