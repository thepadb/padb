mod api_key;
mod coaster;
mod country;
pub(crate) mod district;
mod dump;
pub(crate) mod event;
pub(crate) mod hotel;
pub(crate) mod manufacturer;
pub(crate) mod meet_and_greet;
pub(crate) mod moderation;
pub(crate) mod occurrence_member;
pub(crate) mod operator;
mod park;
mod partial_date;
pub(crate) mod placed;
pub(crate) mod resort;
pub(crate) mod restaurant;
pub(crate) mod review;
mod revision;
pub(crate) mod ride;
pub(crate) mod ride_model;
pub(crate) mod shop;
pub(crate) mod show;
mod simple_placed;
mod user;
pub(crate) mod walk_through;

pub use api_key::ApiKey;
pub use coaster::{CoasterStats, RideCoaster, RideModelCoaster};
pub use country::{Country, is_alpha_2};
pub use district::{District, DistrictNameHistory, DistrictStatusHistory};
pub use dump::{Dump, DumpFile};
pub use event::{
    Event, EventName, EventSave, EventSaveResult, Occurrence, OccurrenceEntry, OccurrenceSave,
    Season,
};
pub use hotel::{Hotel, HotelNameHistory, HotelStatusHistory};
pub use manufacturer::{
    Manufacturer, ManufacturerNameHistory, ManufacturerSave, ManufacturerSaveResult,
};
pub use meet_and_greet::{MeetAndGreet, MeetAndGreetNameHistory, MeetAndGreetStatusHistory};
pub(crate) use meet_and_greet::{MeetAndGreetSave, MeetAndGreetSaveResult};
pub use occurrence_member::{MemberKind, MemberRef, OccurrenceMember, OccurrenceMemberEntry};
pub use operator::{
    Operator, OperatorHistoryEntry, OperatorHistorySave, OperatorNameHistory, OperatorRef,
    OperatorSave, OperatorSaveResult,
};
pub(crate) use park::ParkDetails;
pub use park::{
    Area, AreaSave, InvalidParkSave, Park, ParkFields, ParkNameHistory, ParkOperatorHistory,
    ParkSave, ParkSaveResult, ParkStatus, ParkStatusHistory, StatusHistoryEntry,
};
pub use partial_date::{DatePrecision, PartialDate};
pub(crate) use placed::{HistoryEdit, PlacedRefusal, Placement, SaveResult, save};
pub use resort::{Resort, ResortNameHistory, ResortOperatorHistory, ResortStatusHistory};
pub use restaurant::{Restaurant, RestaurantName, RestaurantStatus};
pub(crate) use restaurant::{RestaurantSave, RestaurantSaveResult};
pub use revision::{Change, NameHistoryEntry, RecordType, Revision, RevisionState};
pub use ride::{Category, Ride, RideNameHistory, RideStatusHistory};
pub(crate) use ride::{NewRide, RideDetailsChange, RideRefusal, RideSave, RideSaveResult};
pub use ride_model::{
    RideModel, RideModelNameHistory, RideModelSave, RideModelSaveResult, RideModelStats,
};
pub use shop::{Shop, ShopName, ShopStatus};
pub(crate) use shop::{ShopSave, ShopSaveResult};
pub use show::{Show, ShowNameHistory, ShowStatusHistory};
pub(crate) use show::{ShowSave, ShowSaveResult};
pub use user::{CURRENT_TERMS_VERSION, DELETED_USERNAME_PREFIX, Role, SYSTEM_USERNAME, User};
pub use walk_through::{WalkThrough, WalkThroughNameHistory, WalkThroughStatusHistory};
pub(crate) use walk_through::{WalkThroughSave, WalkThroughSaveResult};

typegen::models!(User, Park, Area, ParkStatusHistory, ParkNameHistory);
