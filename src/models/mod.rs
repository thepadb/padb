mod country;
pub(crate) mod moderation;
mod park;
mod partial_date;
pub(crate) mod review;
mod revision;
mod user;

pub use country::{Country, is_alpha_2};
pub(crate) use park::ParkDetails;
pub use park::{
    Area, AreaSave, InvalidParkSave, Park, ParkNameHistory, ParkSave, ParkSaveResult, ParkSections,
    ParkStatus, ParkStatusHistory,
};
pub use partial_date::{DatePrecision, PartialDate};
pub use revision::{
    Change, NameHistoryEntry, ParkChanges, RecordType, Revision, RevisionState, StatusHistoryEntry,
};
pub use user::{CURRENT_TERMS_VERSION, DELETED_USERNAME_PREFIX, Role, SYSTEM_USERNAME, User};

typegen::models!(User, Park, Area, ParkStatusHistory, ParkNameHistory);
