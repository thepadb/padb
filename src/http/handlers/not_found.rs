use laravel::head::{self, Head, Robots};
use laravel::inertia::Page;
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Serialize, JsonSchema, typegen::Page)]
pub struct NotFoundProps {
    pub status: u16,
}

pub async fn show() -> Page {
    head::merge(
        Head::new()
            .title("Not found")
            .robots([Robots::NoIndex, Robots::Follow]),
    );
    typegen::render(NotFoundProps { status: 404 }).with_status(404)
}
