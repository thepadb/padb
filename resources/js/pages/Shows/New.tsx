import { SimplePlacedNew } from '@/components/simple-placed-new';
import { store } from '@/generated/routes/shows';
import type { ShowNewProps } from '@/generated/types';

export default function ShowNew(props: ShowNewProps) {
    return <SimplePlacedNew {...props} action={store.url()} label="Show" />;
}
