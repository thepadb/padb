use std::process::ExitCode;

use laravel::Application;
use laravel::console::{clap, commands};

mod migrate_isolated;
mod moderation;
mod parks;
mod seed_park;

pub fn run(app: Application) -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().collect();
    if let Some(error) = unknown_command(&app, arguments) {
        eprintln!(
            "{error}\nPark commands:\n  create-park < parks.json\n  update-park <id> < update.json\n  delete-park <id> --as <username> [--reason <reason>]\nModeration commands:\n  set-role <username> <role>\n  promote <username>\n  demote <username>\n  ban <username>\n  unban <username>"
        );
        return ExitCode::from(2);
    }
    app.run()
}

fn unknown_command(app: &Application, arguments: Vec<std::ffi::OsString>) -> Option<clap::Error> {
    if !arguments
        .iter()
        .skip(1)
        .any(|arg| !arg.as_encoded_bytes().starts_with(b"-"))
    {
        return None;
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    runtime.block_on(async {
        app.boot().await.ok()?;
        app.scope(async || {
            commands()
                .try_get_matches_from(arguments)
                .err()
                .filter(|error| error.kind() == clap::error::ErrorKind::InvalidSubcommand)
        })
        .await
    })
}
