use super::simple_placed::simple_placed_api;

simple_placed_api!(
    Restaurant,
    RestaurantPath,
    ListRestaurantsQuery,
    RestaurantRemoved,
    RestaurantPageResource,
    RestaurantResource,
    current_restaurant,
    list_restaurants,
    restaurant,
    restaurant,
    "Restaurant"
);
