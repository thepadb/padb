use super::simple_placed::simple_placed;

simple_placed!(
    Restaurant,
    RestaurantName,
    RestaurantStatus,
    restaurant_id,
    RestaurantSave,
    RestaurantSaveResult,
    RestaurantChanges,
    restaurant,
    RestaurantResource,
    from_restaurant,
    "Restaurant",
    "restaurant",
    multi(hotel_id, district_id)
);
