import { describe, expect, it } from 'vitest';
import { groupByArea } from './placed';
import { recordReviews } from './review';

describe('groupByArea', () => {
    const areas = [
        { id: 'a1', name: 'Fantasyland' },
        { id: 'a2', name: 'Main Street' },
    ];

    it('groups records in the Park Area order with unassigned last', () => {
        const items = [
            { id: 's1', name: 'Parade', area_id: null },
            { id: 's2', name: 'Stage Show', area_id: 'a2' },
            { id: 's3', name: 'Castle Show', area_id: 'a1' },
        ];
        expect(groupByArea(areas, items)).toEqual([
            { area: areas[0], items: [items[2]] },
            { area: areas[1], items: [items[1]] },
            { area: null, items: [items[0]] },
        ]);
    });

    it('leaves out empty Areas', () => {
        const items = [{ id: 's2', name: 'Stage Show', area_id: 'a2' }];
        expect(groupByArea(areas, items)).toEqual([{ area: areas[1], items }]);
    });
});

describe('recordReviews.show', () => {
    it('describes Show creation and edits', () => {
        const fields = recordReviews.show.fields(
            {
                name: { from: null, to: 'Night Parade' },
                park: { from: null, to: { id: 'p1', name: 'Magic Park' } },
                area: { from: null, to: { id: 'a1', name: 'Main Street' } },
            },
            null,
        );
        expect(fields.map(field => field.key)).toEqual(['name', 'park', 'area']);
        expect(recordReviews.show.recordUrl({ id: 's1', name: 'Night Parade' })).toBe('/shows/s1');
    });
});
