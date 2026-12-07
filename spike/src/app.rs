use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, example_middleware, read_only_database};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_providers(|providers| {
            providers.add(typegen::TypegenServiceProvider::default());
            // PROTOTYPE: passwordless users can't confirm a password, so the real app swaps in its recent sign-in check here.
            providers.add(
                laravel_passkey::PasskeysServiceProvider::<User>::new()
                    .management_middleware(laravel::http::MiddlewareGroup::new()),
            );
            providers.add(
                laravel_openapi::OpenApiServiceProvider::new().operation(crate::http::handlers::api::parks::show, |op| {
                    op.summary("Show a Park").response_with::<crate::http::handlers::api::parks::ParkResource>(200, "The Park")
                }),
            );
        })
        .with_config(|config, env| {
            config.set(crate::mail::SmtpConfig {
                host: env.get("MAIL_HOST").unwrap_or_else(|| "127.0.0.1".into()),
                port: env.get("MAIL_PORT").unwrap_or(1025),
                username: env.get("MAIL_USERNAME"),
                password: env.get("MAIL_PASSWORD"),
                encryption: env.get("MAIL_ENCRYPTION").unwrap_or_else(|| "none".into()),
            });
            config.mail.add_mailer("smtp", laravel::config::mail::MailerConfig::custom("smtp"));
            config.section_mut::<laravel_openapi::OpenApiConfig>().api_path = laravel_openapi::ApiPath::new("api/v1");
        })
        .with_services(|app| {
            app.mail().extend("smtp", async |app, _mailer| crate::mail::SmtpTransport::new(app.config().section::<crate::mail::SmtpConfig>()));
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
            middleware.api(|api| {
                api.append(read_only_database);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
