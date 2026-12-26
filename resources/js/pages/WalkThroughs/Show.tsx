import { SimplePlacedSheet } from '@/components/simple-placed-sheet';
import type { WalkThroughShowProps } from '@/generated/types';
import { walk_throughActions } from '@/lib/simple-placed';

export default function WalkThroughShow(props: WalkThroughShowProps) {
    return (
        <SimplePlacedSheet {...props} show={props.walk_through} actions={walk_throughActions(props.walk_through.id)} />
    );
}
