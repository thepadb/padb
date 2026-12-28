import { SimplePlacedRemoved } from '@/components/simple-placed-removed';
import type { ShopRemovedProps } from '@/generated/types';
import { shopActions } from '@/lib/simple-placed';

export default function ShopRemoved(props: ShopRemovedProps) {
    return <SimplePlacedRemoved {...props} actions={shopActions(props.id)} />;
}
