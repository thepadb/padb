use laravel::inertia::Page;
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Serialize, JsonSchema, typegen::Page)]
pub struct HomeProps {}

pub async fn show() -> Page {
    typegen::render(HomeProps {})
}
