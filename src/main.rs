use std::process::ExitCode;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let app = app::create();
    laravel_openapi::remember_routes(&app);
    app::run(app)
}
