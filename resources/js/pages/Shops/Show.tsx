import { SimplePlacedSheet } from '@/components/simple-placed-sheet';
import type { ShopShowProps } from '@/generated/types';
import { shopActions } from '@/lib/simple-placed';

export default function ShopShow(props: ShopShowProps) {
    return (
        <SimplePlacedSheet
            {...props}
            show={props.shop}
            ownerChoices={props.owner_choices}
            actions={shopActions(props.shop.id)}
        />
    );
}
