mod coaster;
mod country;
pub(crate) mod manufacturer;
pub(crate) mod moderation;
mod park;
mod partial_date;
pub(crate) mod review;
mod revision;
pub(crate) mod ride;
pub(crate) mod ride_model;
mod user;

pub use coaster::{CoasterStats, RideCoaster, RideModelCoaster};
pub use country::{Country, is_alpha_2};
pub use manufacturer::{
    Manufacturer, ManufacturerNameHistory, ManufacturerSave, ManufacturerSaveResult,
};
pub(crate) use park::ParkDetails;
pub use park::{
    Area, AreaSave, InvalidParkSave, Park, ParkFields, ParkNameHistory, ParkSave, ParkSaveResult,
    ParkStatus, ParkStatusHistory, StatusHistoryEntry,
};
pub use partial_date::{DatePrecision, PartialDate};
pub use revision::{Change, NameHistoryEntry, RecordType, Revision, RevisionState};
pub use ride::{Category, Ride, RideNameHistory, RideSave, RideSaveResult, RideStatusHistory};
pub use ride_model::{
    RideModel, RideModelNameHistory, RideModelSave, RideModelSaveResult, RideModelStats,
};
pub use user::{CURRENT_TERMS_VERSION, DELETED_USERNAME_PREFIX, Role, SYSTEM_USERNAME, User};

typegen::models!(User, Park, Area, ParkStatusHistory, ParkNameHistory);
