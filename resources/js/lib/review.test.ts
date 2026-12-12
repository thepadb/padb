import { describe, expect, it } from 'vitest';
import type { ParkResource } from '@/generated/types';
import { reviewFieldNames, reviewFields } from './review';

const park: ParkResource = {
    id: 'park',
    name: 'Park',
    country: 'GB',
    resort: null,
    name_history: [{ name: 'Park', first_used: '1994' }],
    status_history: [],
    areas: [{ id: 'area', name: 'Valley' }],
};

describe('reviewFields', () => {
    it('compares the before, proposed and current values', () => {
        const [field] = reviewFields({ country: { from: 'IE', to: 'FR' } }, park);
        expect(field).toEqual({
            key: 'country',
            rows: [{ key: 'country', before: 'Ireland', proposed: 'France' }],
            current: 'United Kingdom',
        });
    });

    it('compares Name History entries and Areas by their names', () => {
        const [names, areas] = reviewFields(
            {
                name_history: { added: [{ position: 1, name: 'New Park', first_used: '2000-05' }] },
                areas: { removed: [{ id: 'area', name: 'Valley' }] },
            },
            park,
        );
        expect(names.current).toBe('Park, first used 1994');
        expect(names.rows[0]).toMatchObject({ label: 'Added entry 2', proposed: 'New Park, first used May 2000' });
        expect(areas.current).toBe('Valley');
        expect(areas.rows[0]).toMatchObject({ label: 'Removed', before: 'Valley', proposed: null });
    });

    it('shows no current or before values for a creation', () => {
        const [field] = reviewFields({ name: { from: null, to: 'New Park' } }, null);
        expect(field.current).toBeNull();
        expect(field.rows[0]).toMatchObject({ before: null, proposed: 'New Park' });
    });

    it('gives each changed field its sheet label and presents history changes entry by entry', () => {
        const fields = reviewFields(
            {
                areas: { added: [{ id: 'new', name: 'Pier' }] },
                name_history: { removed: [{ position: 0, name: 'Old Park', first_used: null }] },
                status_history: {
                    changed: [
                        {
                            position: 0,
                            from: { status: 'operating', began: '1994' },
                            to: { status: 'closed', began: '2000' },
                        },
                    ],
                },
                country: { from: 'IE', to: 'GB' },
                name: { from: 'Old Park', to: 'Park' },
            },
            { ...park, status_history: [{ status: 'operating', began: '1994' }] },
        );
        expect(fields.map(field => reviewFieldNames[field.key])).toEqual([
            'Name',
            'Country',
            'Status History',
            'Name History',
            'Areas',
        ]);
        expect(fields[2]).toMatchObject({
            current: 'Operating, 1994',
            rows: [{ label: 'Changed entry 1', before: 'Operating, 1994', proposed: 'Closed, 2000' }],
        });
        expect(fields[3].rows[0]).toMatchObject({ before: 'Old Park', proposed: null });
        expect(fields[4].rows[0]).toMatchObject({ before: null, proposed: 'Pier' });
    });
});
