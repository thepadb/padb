import { SimplePlacedSheet } from '@/components/simple-placed-sheet';
import type { RestaurantShowProps } from '@/generated/types';
import { restaurantActions } from '@/lib/simple-placed';

export default function RestaurantShow(props: RestaurantShowProps) {
    return (
        <SimplePlacedSheet
            {...props}
            show={props.restaurant}
            ownerChoices={props.owner_choices}
            actions={restaurantActions(props.restaurant.id)}
        />
    );
}
