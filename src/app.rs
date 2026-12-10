use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, OgType};
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, read_only_database};
use crate::models::User;
use crate::routes;

pub const NAME: &str = "Parks & Attractions Database";
const DESCRIPTION: &str = "An open, community-edited database of parks, rides and attractions.";

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        // See ADR 0025.
        .with_providers(|providers| {
            providers.add(typegen::TypegenServiceProvider::default());
            providers.add(laravel_openapi::OpenApiServiceProvider::new().ignore_default_routes());
        })
        .with_config(|config, _| {
            config
                .section_mut::<laravel_openapi::OpenApiConfig>()
                .api_path = laravel_openapi::ApiPath::new("api/v1");
        })
        // See ADR 0026.
        .with_head(|head, _| {
            head.defaults(
                Head::new()
                    .title(NAME)
                    .title_template(format!("%s · {NAME}"))
                    .description(DESCRIPTION)
                    .og_type(OgType::Website)
                    .canonical(),
            );
        })
        .with_routing(|routing, config| {
            let development = !config.app.env.is_production();
            routing
                .web(move |route| routes::web::routes(route, development))
                .api(routes::api::routes);
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
            middleware.api(|api| {
                api.append(read_only_database);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
