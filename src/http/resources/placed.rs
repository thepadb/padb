//! Views of the fields every kind placed at a Park shares. See `models::placed`.

use crate::http::resources::{NameHistoryEntryResource, StatusHistoryEntryResource};
use crate::models::placed::Histories;

pub(crate) fn name_history(histories: &Histories) -> Vec<NameHistoryEntryResource> {
    histories
        .names
        .iter()
        .map(|entry| NameHistoryEntryResource {
            name: entry.name.clone(),
            first_used: entry.first_used,
        })
        .collect()
}

pub(crate) fn status_history(histories: &Histories) -> Vec<StatusHistoryEntryResource> {
    histories
        .statuses
        .iter()
        .map(|entry| StatusHistoryEntryResource {
            status: entry.status,
            began: entry.began,
        })
        .collect()
}
