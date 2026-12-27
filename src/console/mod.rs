use std::process::ExitCode;

use laravel::Application;
use laravel::console::{clap, commands};
use laravel::schedule::{self, Schedule};

mod districts;
mod dumps;
mod events;
mod hotels;
mod manufacturers;
mod meet_and_greets;
mod migrate_isolated;
mod moderation;
mod operators;
mod parks;
mod resorts;
mod restaurants;
mod ride_models;
mod rides;
mod seed_parks;
mod shops;
mod shows;
mod walk_throughs;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .command("dumps:publish")
        .daily()
        .on_one_runner()
        .without_overlapping();
}

pub fn run(app: Application) -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().collect();
    if let Some((error, help)) = unknown_command(&app, arguments) {
        eprintln!("{error}\n{help}");
        return ExitCode::from(2);
    }
    app.run()
}

fn unknown_command(
    app: &Application,
    arguments: Vec<std::ffi::OsString>,
) -> Option<(clap::Error, clap::builder::StyledStr)> {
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
            let mut command = commands();
            command
                .try_get_matches_from_mut(arguments)
                .err()
                .filter(|error| error.kind() == clap::error::ErrorKind::InvalidSubcommand)
                .map(|error| (error, command.render_help()))
        })
        .await
    })
}
