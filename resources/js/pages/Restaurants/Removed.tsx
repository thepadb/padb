import { SimplePlacedRemoved } from '@/components/simple-placed-removed';
import type { RestaurantRemovedProps } from '@/generated/types';
import { restaurantActions } from '@/lib/simple-placed';

export default function RestaurantRemoved(props: RestaurantRemovedProps) {
    return <SimplePlacedRemoved {...props} actions={restaurantActions(props.id)} />;
}
