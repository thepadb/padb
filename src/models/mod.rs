mod coaster;
mod country;
pub(crate) mod manufacturer;
pub(crate) mod moderation;
pub(crate) mod operator;
mod park;
mod partial_date;
pub(crate) mod placed;
pub(crate) mod review;
mod revision;
pub(crate) mod ride;
pub(crate) mod ride_model;
pub(crate) mod show;
mod user;

pub use coaster::{CoasterStats, RideCoaster, RideModelCoaster};
pub use country::{Country, is_alpha_2};
pub use manufacturer::{
    Manufacturer, ManufacturerNameHistory, ManufacturerSave, ManufacturerSaveResult,
};
pub use operator::{Operator, OperatorNameHistory, OperatorSave, OperatorSaveResult};
pub(crate) use park::ParkDetails;
pub use park::{
    Area, AreaSave, InvalidParkSave, OperatorHistoryEntry, OperatorHistorySave, OperatorRef, Park,
    ParkFields, ParkNameHistory, ParkOperatorHistory, ParkSave, ParkSaveResult, ParkStatus,
    ParkStatusHistory, StatusHistoryEntry,
};
pub use partial_date::{DatePrecision, PartialDate};
pub(crate) use placed::{HistoryEdit, PlacedRefusal, Placement, SaveResult, save};
pub use revision::{Change, NameHistoryEntry, RecordType, Revision, RevisionState};
pub use ride::{Category, Ride, RideNameHistory, RideStatusHistory};
pub(crate) use ride::{NewRide, RideDetailsChange, RideRefusal, RideSave, RideSaveResult};
pub use ride_model::{
    RideModel, RideModelNameHistory, RideModelSave, RideModelSaveResult, RideModelStats,
};
pub use show::{Show, ShowNameHistory, ShowStatusHistory};
pub(crate) use show::{ShowSave, ShowSaveResult};
pub use user::{CURRENT_TERMS_VERSION, DELETED_USERNAME_PREFIX, Role, SYSTEM_USERNAME, User};

typegen::models!(User, Park, Area, ParkStatusHistory, ParkNameHistory);
