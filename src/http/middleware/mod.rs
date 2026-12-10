mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

// See ADR 0020.
#[middleware]
pub async fn read_only_database(request: Request, next: Next) -> Response {
    if laravel::config().app.env.as_str() == "testing" {
        return next.run(request).await;
    }
    laravel::db::using_connection("read_only", next.run(request)).await
}
