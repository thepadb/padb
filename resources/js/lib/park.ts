import type { ParkPageResource, ParkResource } from '@/generated/types';
import { show as showPark } from '@/generated/routes/parks';

/** `<id>-<slug>` for a Park's URL, or just the ID when its name has no letters or digits. See ADR 0008 */
export function parkParam(park: Pick<ParkResource, 'id' | 'name'>): string {
    const slug = park.name
        .normalize('NFKD')
        .replace(/\p{M}/gu, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-|-$/g, '');
    return slug ? `${park.id}-${slug}` : park.id;
}

/** URL path to a Park's page, using the generated route helper. */
export function parkUrl(park: Pick<ParkResource, 'id' | 'name'>): string {
    return showPark.url({ park: parkParam(park) });
}

/** Fetches one cursor-paged slice of Parks from the public API. */
export async function fetchParksPage(
    after: string | undefined,
    country?: string,
): Promise<{ items: Array<ParkResource>; next: string | null } | null> {
    const params = new URLSearchParams();
    if (after) params.set('after', after);
    if (country) params.set('country', country);
    const query = params.toString();
    const response = await fetch(`/api/v1/parks${query ? `?${query}` : ''}`);
    if (!response.ok) return null;
    const page = (await response.json()) as ParkPageResource;
    return { items: page.parks, next: page.next };
}
