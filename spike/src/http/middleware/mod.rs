mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

/// PROTOTYPE: every `/api` request runs on the read-only connection.
#[middleware]
pub async fn read_only_database(request: Request, next: Next) -> Response {
    laravel::db::using_connection("read_only", next.run(request)).await
}
