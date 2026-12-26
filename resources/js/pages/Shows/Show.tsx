import { SimplePlacedSheet } from '@/components/simple-placed-sheet';
import type { ShowShowProps } from '@/generated/types';
import { showActions } from '@/lib/simple-placed';

export default function ShowShow(props: ShowShowProps) {
    return <SimplePlacedSheet {...props} show={props.show} actions={showActions(props.show.id)} />;
}
