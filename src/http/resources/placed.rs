//! Views of the fields every kind placed at a Park shares. See `models::placed`.

use crate::http::resources::event::{EventRefResource, SeasonalOccurrenceResource};
use crate::http::resources::{NameHistoryEntryResource, StatusHistoryEntryResource};
use crate::models::placed::Histories;
use crate::models::{Event, Occurrence, PartialDate};

pub(crate) fn seasonal_occurrences(
    memberships: Option<&Vec<(Event, Occurrence)>>,
) -> Vec<SeasonalOccurrenceResource> {
    memberships
        .into_iter()
        .flatten()
        .filter_map(|(event, occurrence)| {
            Some(SeasonalOccurrenceResource {
                id: occurrence.id.to_string(),
                event: EventRefResource {
                    id: event.id.to_string(),
                    name: event.name.clone(),
                },
                start: PartialDate::from_stored(occurrence.start_date, occurrence.start_precision)?,
                end: PartialDate::read_stored(occurrence.end_date, occurrence.end_precision),
            })
        })
        .collect()
}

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
