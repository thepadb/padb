import { SimplePlacedRemoved } from '@/components/simple-placed-removed';
import type { ShowRemovedProps } from '@/generated/types';
import { showActions } from '@/lib/simple-placed';

export default function ShowRemoved(props: ShowRemovedProps) {
    return <SimplePlacedRemoved {...props} actions={showActions(props.id)} />;
}
