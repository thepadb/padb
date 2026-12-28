import type { AreaResource, Category, RideModelOption, RideSummaryResource } from '@/generated/types';

type RideStats = { category: Category | null; minHeight: string; maxHeight: string };

// See ADR 0006
export function copyRideModelStats<T extends RideStats>(
    form: T,
    model: Pick<RideModelOption, 'category' | 'min_height_cm' | 'max_height_cm'>,
): Omit<T, keyof RideStats> & RideStats {
    return {
        ...form,
        category: model.category,
        minHeight: String(model.min_height_cm ?? ''),
        maxHeight: String(model.max_height_cm ?? ''),
    };
}

// Keep in step with `Category` in `src/models/ride.rs` and the `rides.category` check constraint.
export const categoryNames: Record<Category, string> = {
    coaster: 'Roller Coaster',
    flat: 'Flat Ride',
    dark: 'Dark Ride',
    water: 'Water Ride',
    transport: 'Transport Ride',
};

export const categories = Object.keys(categoryNames) as Array<Category>;

export function categoryName(category: Category): string {
    return categoryNames[category];
}

export function rideUrl(ride: { id: string }): string {
    return `/rides/${ride.id}`;
}

export function formatHeightCm(height: number | null): string | null {
    return height === null ? null : `${height} cm`;
}

export type RideAreaGroup = {
    area: AreaResource | null;
    rides: Array<RideSummaryResource>;
};

/** Groups a Park's Rides by Area in the Park's Area order, with unassigned Rides last. */
export function groupRidesByArea(
    areas: ReadonlyArray<AreaResource>,
    rides: ReadonlyArray<RideSummaryResource>,
): Array<RideAreaGroup> {
    const byArea = new Map<string, Array<RideSummaryResource>>();
    const unassigned: Array<RideSummaryResource> = [];
    const knownAreas = new Set(areas.map(area => area.id));
    for (const ride of rides) {
        if (ride.area_id && knownAreas.has(ride.area_id)) {
            const list = byArea.get(ride.area_id);
            if (list) list.push(ride);
            else byArea.set(ride.area_id, [ride]);
        } else {
            unassigned.push(ride);
        }
    }
    const groups: Array<RideAreaGroup> = [];
    for (const area of areas) {
        const list = byArea.get(area.id);
        if (list && list.length > 0) {
            groups.push({ area, rides: list });
        }
    }
    if (unassigned.length > 0) {
        groups.push({ area: null, rides: unassigned });
    }
    return groups;
}
