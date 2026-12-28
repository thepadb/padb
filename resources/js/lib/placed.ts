import type { AreaResource } from '@/generated/types';

export type AreaGroup<T> = {
    area: AreaResource | null;
    items: Array<T>;
};

/** Groups a Park's records by Area in the Park's Area order, with unassigned records last. */
export function groupByArea<T extends { area_id: string | null }>(
    areas: ReadonlyArray<AreaResource>,
    items: ReadonlyArray<T>,
): Array<AreaGroup<T>> {
    const byArea = new Map<string, Array<T>>();
    const unassigned: Array<T> = [];
    const knownAreas = new Set(areas.map(area => area.id));
    for (const item of items) {
        if (item.area_id && knownAreas.has(item.area_id)) {
            const list = byArea.get(item.area_id);
            if (list) list.push(item);
            else byArea.set(item.area_id, [item]);
        } else {
            unassigned.push(item);
        }
    }
    const groups: Array<AreaGroup<T>> = [];
    for (const area of areas) {
        const list = byArea.get(area.id);
        if (list && list.length > 0) {
            groups.push({ area, items: list });
        }
    }
    if (unassigned.length > 0) {
        groups.push({ area: null, items: unassigned });
    }
    return groups;
}
