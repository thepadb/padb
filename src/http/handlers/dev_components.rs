use laravel::head::{self, Head};
use laravel::inertia::Page;
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Dev/Components")]
pub struct ComponentsProps {}

pub async fn show() -> Page {
    head::merge(Head::new().title("Components"));
    typegen::render(ComponentsProps {})
}
