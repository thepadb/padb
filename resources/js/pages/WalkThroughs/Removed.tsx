import { SimplePlacedRemoved } from '@/components/simple-placed-removed';
import type { WalkThroughRemovedProps } from '@/generated/types';
import { walk_throughActions } from '@/lib/simple-placed';

export default function WalkThroughRemoved(props: WalkThroughRemovedProps) {
    return <SimplePlacedRemoved {...props} actions={walk_throughActions(props.id)} />;
}
