import { SimplePlacedNew } from '@/components/simple-placed-new';
import { store } from '@/generated/routes/restaurants';
import type { RestaurantNewProps } from '@/generated/types';

export default function RestaurantNew(props: RestaurantNewProps) {
    return <SimplePlacedNew {...props} action={store.url()} label="Restaurant" />;
}
