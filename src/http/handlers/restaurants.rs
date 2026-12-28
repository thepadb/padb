use super::simple_placed::simple_placed_handlers;

simple_placed_handlers!(
    Restaurant,
    RestaurantPath,
    RestaurantShowProps,
    RestaurantNewProps,
    RestaurantRemovedProps,
    RestaurantResource,
    RestaurantSave,
    RestaurantSaveResult,
    BrowseRestaurantPage,
    browse_restaurants,
    current_restaurant,
    new_restaurant,
    require_restaurant_contributor,
    browse_restaurants,
    restaurant,
    restaurant,
    "Restaurants/Show",
    "Restaurants/New",
    "Restaurants/Removed",
    "Restaurant",
    "/restaurants",
    "restaurant"
);
