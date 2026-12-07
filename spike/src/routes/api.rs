use laravel::prelude::*;
use serde_json::json;

use crate::models::Park;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.prefix("/v1").group(|route| {
        route.get("/parks/{park}", crate::http::handlers::api::parks::show);
        // PROTOTYPE: proves the role refuses writes.
        route.get("/spike-write", async || -> laravel::Result<Json<Park>> {
            Ok(Json(laravel::model::create!(Park { name: "Nope", country: "GB" }).await?))
        });
    });

    route.fallback(async || laravel::abort(404));
}
