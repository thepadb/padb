use super::simple_placed::simple_placed_resources;

simple_placed_resources!(
    Restaurant,
    RestaurantStatus,
    RestaurantSummaryResource,
    RestaurantResource,
    RestaurantPageResource,
    BrowseRestaurant,
    BrowseRestaurantPage,
    browse_restaurants,
    from_restaurant,
    current_restaurant,
    list_restaurants,
    list_park_restaurants,
    load_restaurant_resources,
    restaurant_id,
    restaurants,
    "restaurants",
    OwnerResource,
    list_owner_restaurants
);
