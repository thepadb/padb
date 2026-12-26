import { ride_models as index } from '@/generated/routes/web_reads';
import { show } from '@/generated/routes/ride_models';
import type { RideModelsIndexProps } from '@/generated/types';

export function rideModelUrl({ id }: { id: string }): string {
    return show.url({ ride_model: id });
}

export async function fetchRideModelsPage(after: string | undefined) {
    const response = await fetch(index.url({ query: { after } }));
    if (!response.ok) return null;
    const page = (await response.json()) as RideModelsIndexProps;
    return { items: page.ride_models, next: page.next };
}
