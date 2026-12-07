// PROTOTYPE
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::models::{Park, ParkName};

pub async fn show(park: Park) -> laravel::Result<Page> {
    head::merge(Head::new().title(&park.name));
    let names = ParkName::query().filter(ParkName::park_id.eq(park.id)).order_by(ParkName::position).get().await?;
    Ok(inertia::render("Parks/Show", props! { park, names }))
}
