use laravel::head::{self, Head};
use laravel::inertia::Page;
use laravel::routing::Params;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::handlers::not_found;
use crate::http::resources::{
    ContributorProfile, DEFAULT_LIMIT, RevisionPage, RevisionScope, find_contributor,
    list_revisions,
};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ContributorPath {
    /// The Contributor's username, in any case.
    pub username: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Contributors/Show")]
pub struct ContributorShowProps {
    pub contributor: ContributorProfile,
    pub revisions: RevisionPage,
}

pub async fn show(Params(path): Params<ContributorPath>) -> laravel::Result<Page> {
    let Some((id, contributor)) = find_contributor(&path.username).await? else {
        return Ok(not_found::show().await);
    };
    let revisions = list_revisions(RevisionScope::Contributor(id), None, DEFAULT_LIMIT).await?;
    head::merge(Head::new().title(contributor.username.clone()));
    Ok(typegen::render(ContributorShowProps {
        contributor,
        revisions,
    }))
}
