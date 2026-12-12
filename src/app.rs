use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, OgType};
use laravel::{Application, inertia, model};

use crate::http::handlers::api;
use crate::http::middleware::{HandleInertiaRequests, read_only_database};
use crate::http::resources::{ErrorBody, ParkPageResource, ParkResource};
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
            providers.add(
                laravel_openapi::OpenApiServiceProvider::new()
                    .ignore_default_routes()
                    .operation(api::health::show, |operation| {
                        operation
                            .summary("Health check")
                            .description("Answers while the process can serve requests.")
                            .tag("System")
                            .unauthenticated()
                            .response_with::<String>(200, "Service is healthy")
                    })
                    .operation(api::parks::index, |operation| {
                        operation
                            .summary("List Parks")
                            .description("Returns Parks oldest first, paged by UUIDv7 cursor and optionally filtered by Country.")
                            .tag("Parks")
                            .unauthenticated()
                            .query::<api::parks::ListParksQuery>()
                            .response_with::<ParkPageResource>(200, "A page of Parks")
                            .response_with::<ErrorBody>(400, "Invalid cursor, limit or country")
                    })
                    .operation(api::parks::show, |operation| {
                        operation
                            .summary("Get a Park")
                            .description("Returns a single Park with its Areas, Status History and Name History.")
                            .tag("Parks")
                            .unauthenticated()
                            .path::<api::parks::ParkPath>()
                            .response_with::<ParkResource>(200, "The requested Park")
                            .response_with::<ErrorBody>(400, "Not a Park ID")
                            .response_with::<ErrorBody>(404, "No Park with that ID")
                    }),
            );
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
