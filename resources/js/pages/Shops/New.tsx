import { SimplePlacedNew } from '@/components/simple-placed-new';
import { store } from '@/generated/routes/shops';
import type { ShopNewProps } from '@/generated/types';

export default function ShopNew(props: ShopNewProps) {
    return <SimplePlacedNew {...props} action={store.url()} label="Shop" />;
}
