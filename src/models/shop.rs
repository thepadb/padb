use super::simple_placed::simple_placed;

simple_placed!(
    Shop,
    ShopName,
    ShopStatus,
    shop_id,
    ShopSave,
    ShopSaveResult,
    ShopChanges,
    shop,
    ShopResource,
    from_shop,
    "Shop",
    "shop",
    multi(hotel_id, district_id)
);
