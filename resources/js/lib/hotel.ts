import { show } from '@/generated/routes/hotels';
import type { HotelResource } from '@/generated/types';

export function hotelUrl({ id, name }: Pick<HotelResource, 'id' | 'name'>): string {
    const slug = name
        .replace(/[^a-z0-9]+/gi, '-')
        .replace(/^-|-$/g, '')
        .toLowerCase();
    return show.url({ hotel: slug ? `${id}-${slug}` : id });
}
