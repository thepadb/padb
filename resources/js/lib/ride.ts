import type {
    AreaResource,
    Category,
    CoasterStatsResource,
    RideModelOption,
    RideSummaryResource,
} from '@/generated/types';

export const coasterFields = {
    height_m: 'Height',
    drop_m: 'Drop',
    length_m: 'Track length',
    top_speed_kmh: 'Top speed',
    inversions: 'Inversions',
    launched: 'Launched',
};

type CoasterField = keyof typeof coasterFields;
export const coasterKeys = Object.keys(coasterFields) as Array<CoasterField>;
export type CoasterDraft = Record<CoasterField, string>;
type RideStats = { category: Category | null; minHeight: string; maxHeight: string; coaster: CoasterDraft };

export function coasterDraft(stats?: CoasterStatsResource | null, draft?: string): CoasterDraft {
    if (draft) return JSON.parse(draft) as CoasterDraft;
    return {
        height_m: String(stats?.height_m ?? ''),
        drop_m: String(stats?.drop_m ?? ''),
        length_m: String(stats?.length_m ?? ''),
        top_speed_kmh: String(stats?.top_speed_kmh ?? ''),
        inversions: String(stats?.inversions ?? ''),
        launched: String(stats?.launched ?? ''),
    };
}

export function groupCoasterFields(data: Record<string, FormDataEntryValue>) {
    if (data.category === 'coaster') {
        data.coaster = JSON.stringify(Object.fromEntries(coasterKeys.map(field => [field, data[field]])));
        for (const field of coasterKeys) delete data[field];
    }
    return data;
}

export function coasterUnit(field: CoasterField): string {
    if (field === 'top_speed_kmh') return 'km/h';
    return field.endsWith('_m') ? 'm' : '';
}

export function formatCoasterValue(field: CoasterField, value: number | boolean | null): string | null {
    if (value === null) return null;
    if (typeof value === 'boolean') return value ? 'Yes' : 'No';
    const unit = coasterUnit(field);
    return unit ? `${value} ${unit}` : String(value);
}

// See ADR 0006
export function copyRideModelStats<T extends RideStats>(
    form: T,
    model: Pick<RideModelOption, 'category' | 'min_height_cm' | 'max_height_cm' | 'coaster'>,
    keepCategory = false,
): Omit<T, keyof RideStats> & RideStats {
    const category = keepCategory ? form.category : model.category;
    return {
        ...form,
        category,
        minHeight: String(model.min_height_cm ?? ''),
        maxHeight: String(model.max_height_cm ?? ''),
        coaster:
            category === 'coaster'
                ? model.category === 'coaster'
                    ? coasterDraft(model.coaster)
                    : form.coaster
                : coasterDraft(),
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
