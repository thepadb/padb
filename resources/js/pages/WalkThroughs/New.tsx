import { SimplePlacedNew } from '@/components/simple-placed-new';
import { store } from '@/generated/routes/walk_throughs';
import type { WalkThroughNewProps } from '@/generated/types';

export default function WalkThroughNew(props: WalkThroughNewProps) {
    return <SimplePlacedNew {...props} action={store.url()} label="Walk-through" />;
}
