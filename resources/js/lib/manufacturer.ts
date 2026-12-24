import { index as listManufacturers } from '@/generated/routes/api/manufacturers';
import { show } from '@/generated/routes/manufacturers';
import type { ManufacturersIndexProps } from '@/generated/types';

export function manufacturerUrl({ id }: { id: string }): string {
    return show.url({ manufacturer: id });
}

export async function fetchManufacturersPage(after: string | undefined) {
    const response = await fetch(listManufacturers.url({ query: { after } }));
    if (!response.ok) return null;
    const page = (await response.json()) as ManufacturersIndexProps;
    return { items: page.manufacturers, next: page.next };
}
