use reqwest as _;

mod app;
mod config;
mod console;
pub mod dump;
pub mod http;
mod mail;
pub mod models;
pub mod routes;
pub mod testing;

#[path = "../database/seeders/mod.rs"]
pub mod seeders;

pub use app::{configure, create};
pub use console::run;
