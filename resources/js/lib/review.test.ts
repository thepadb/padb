import { describe, expect, it } from 'vitest';
import type { ManufacturerResource, ParkResource, RideResource } from '@/generated/types';
import { recordReviews, skippedFieldNames, withRejected } from './review';

const { fields: reviewFields, fieldNames: reviewFieldNames } = recordReviews.park;

describe('Manufacturer review', () => {
    const record = recordReviews.manufacturer;
    const manufacturer: ManufacturerResource = {
        id: 'manufacturer-id',
        name: 'Foundry',
        country: 'GB-ENG',
        name_history: [{ name: 'Foundry', first_used: '1980' }],
    };

    it('describes name, optional country and Name History changes', () => {
        expect(
            record.fields(
                {
                    name: { from: 'Foundry', to: 'Works' },
                    country: { from: 'GB-ENG', to: null },
                    name_history: { added: [{ position: 1, name: 'Works', first_used: '2000-05' }] },
                },
                manufacturer,
            ),
        ).toEqual([
            { key: 'name', rows: [{ key: 'name', before: 'Foundry', proposed: 'Works' }], current: 'Foundry' },
            {
                key: 'country',
                rows: [{ key: 'country', before: 'England', proposed: null }],
                current: 'England',
            },
            {
                key: 'name_history',
                rows: [
                    { key: 'added-1', label: 'Added entry 2', before: null, proposed: 'Works, first used May 2000' },
                ],
                current: 'Foundry, first used 1980',
            },
        ]);
    });

    it('handles a creation with no current record and no country change', () => {
        expect(record.fields({ name: { from: null, to: 'Foundry' } }, null)).toEqual([
            { key: 'name', rows: [{ key: 'name', before: null, proposed: 'Foundry' }], current: null },
        ]);
        expect(record.fields({}, null)).toEqual([]);
        expect(record.url(null)).toBeNull();
        expect(record.url(manufacturer)).toBe('/manufacturers/manufacturer-id');
        expect(record.recordUrl({ id: manufacturer.id, name: null })).toBe(record.url(manufacturer));
        expect(record.label).toBe('Manufacturer');
        expect(record.fieldNames.name_history).toBe('Name History');
    });
});

it('compares a Ride’s Relocation source by name in review', () => {
    const prior = { id: 'prior', name: 'Old Coaster' };
    const source = { id: 'source', name: 'Original Ride' };
    const ride: RideResource = {
        id: 'ride',
        name: 'Relocated Ride',
        park: { id: 'park', name: 'New Park' },
        category: 'coaster',
        area: null,
        manufacturer: null,
        ride_model: null,
        relocated_from: prior,
        relocated_to: null,
        min_height_cm: null,
        max_height_cm: null,
        name_history: [],
        status_history: [],
        seasonal: false,
        occurrences: [],
    };
    const { fields, fieldNames } = recordReviews.ride;
    expect(fieldNames.relocated_from).toBe('Relocated from');
    expect(fields({ relocated_from: { from: prior, to: source } }, ride)).toEqual([
        {
            key: 'relocated_from',
            rows: [{ key: 'relocated_from', before: 'Old Coaster', proposed: 'Original Ride' }],
            current: 'Old Coaster',
        },
    ]);
});

const park: ParkResource = {
    id: 'park',
    name: 'Park',
    country: 'GB-ENG',
    resort: null,
    name_history: [{ name: 'Park', first_used: '1994' }],
    status_history: [],
    operator_history: [],
    areas: [{ id: 'area', name: 'Valley' }],
};

it('shows Resort history and resolves Resort revision links', () => {
    const resort = recordReviews.resort;
    expect(resort.fields({}, null)).toEqual([]);
    expect(resort.url(null)).toBeNull();
    expect(resort.recordUrl({ id: 'resort', name: null })).toBe('/resorts/resort');
    expect(
        resort.fields({ status_history: { added: [{ position: 0, status: 'operating', began: null }] } }, null),
    ).toEqual([
        {
            key: 'status_history',
            rows: [{ key: 'added-0', label: 'Added entry 1', before: null, proposed: 'Operating, date unknown' }],
            current: null,
        },
    ]);
});

it('shows a proposed Resort Operator History entry alongside the current one', () => {
    const { fields, fieldNames } = recordReviews.resort;
    const previous = { operator: { id: 'first', name: 'First Operator' }, took_over: '1994' };
    const next = { operator: { id: 'second', name: 'Second Operator' }, took_over: '2001-05' };
    expect(fieldNames.operator_history).toBe('Operator History');
    expect(
        fields(
            { operator_history: { changed: [{ position: 0, from: previous, to: next }] } },
            {
                id: 'resort',
                name: 'Resort',
                country: 'GB-ENG',
                name_history: [],
                status_history: [],
                operator_history: [previous],
            },
        ),
    ).toMatchObject([
        {
            key: 'operator_history',
            current: 'First Operator, 1994',
            rows: [{ before: 'First Operator, 1994', proposed: 'Second Operator, May 2001' }],
        },
    ]);
});

it('shows a Hotel’s Resort in review and resolves Hotel revision links', () => {
    const hotel = recordReviews.hotel;
    expect(hotel.fields({}, null)).toEqual([]);
    expect(hotel.url(null)).toBeNull();
    expect(hotel.recordUrl({ id: 'hotel', name: null })).toBe('/hotels/hotel');
    expect(hotel.fields({ resort_id: { from: null, to: 'resort' } }, null)).toEqual([
        { key: 'resort_id', rows: [{ key: 'resort_id', before: null, proposed: 'resort' }], current: null },
    ]);
});

it('shows a District’s Resort in review and resolves District revision links', () => {
    const district = recordReviews.district;
    expect(district.recordUrl({ id: 'district', name: null })).toBe('/districts/district');
    expect(district.recordUrl({ id: 'district', name: 'Lakeside District' })).toBe(
        '/districts/district-lakeside-district',
    );
    expect(district.fields({ resort_id: { from: null, to: 'resort' } }, null)).toEqual([
        { key: 'resort_id', rows: [{ key: 'resort_id', before: null, proposed: 'resort' }], current: null },
    ]);
});

it('shows a Park’s Resort being set and cleared in review', () => {
    const resort = { id: 'resort', name: 'Resort' };
    expect(reviewFields({ resort: { from: null, to: resort.id } }, park)).toEqual([
        { key: 'resort', rows: [{ key: 'resort', before: null, proposed: resort.id }], current: null },
    ]);
    expect(reviewFields({ resort: { from: resort.id, to: null } }, { ...park, resort })).toEqual([
        { key: 'resort', rows: [{ key: 'resort', before: resort.name, proposed: null }], current: resort.name },
    ]);
});

it('describes an Event’s Occurrences as one list field', () => {
    const payload = { occurrences: { added: [{ position: 0, id: 'new', start: '2025-09', end: null }] } };

    expect(recordReviews.event.fields(payload, null)).toEqual([
        {
            key: 'occurrences',
            rows: [
                { key: 'added-0', label: 'Added entry 1', before: null, proposed: 'From September 2025, no end date' },
            ],
            current: null,
        },
    ]);
});

describe('reviewFields', () => {
    it('compares the before, proposed and current values', () => {
        const [field] = reviewFields({ country: { from: 'IE', to: 'FR' } }, park);
        expect(field).toEqual({
            key: 'country',
            rows: [{ key: 'country', before: 'Ireland', proposed: 'France' }],
            current: 'England',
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

    it('gives each Area its own current value, as Areas are judged one by one', () => {
        const [areas] = reviewFields(
            {
                areas: {
                    removed: [{ id: 'gone', name: 'Pier' }],
                    changed: [{ id: 'area', name: { from: 'Old Valley', to: 'New Valley' } }],
                    added: [{ id: 'new', name: 'Woodland' }],
                },
            },
            park,
        );
        expect(areas.rows.map(row => [row.key, row.current])).toEqual([
            ['gone', null],
            ['area', 'Valley'],
            ['new', null],
        ]);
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
                country: { from: 'IE', to: 'GB-ENG' },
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

describe('withRejected', () => {
    const revision = (id: string, accepted_at: string) => ({ id, accepted_at });

    it('puts a Rejected Revision back where it was, most recently Accepted first', () => {
        const rejected = revision('b', '2026-12-10 10:00:00.0 +00:00:00');
        const shown = [
            revision('a', '2026-12-10 11:00:00.0 +00:00:00'),
            revision('c', '2026-12-10 09:00:00.0 +00:00:00'),
        ];
        expect(withRejected(shown, [rejected]).map(({ id }) => id)).toEqual(['a', 'b', 'c']);
    });

    it('orders Revisions Accepted at the same moment by id, newest first, and never shows one twice', () => {
        const at = '2026-12-10 10:00:00.0 +00:00:00';
        const shown = [revision('c', at), revision('a', at)];
        expect(withRejected(shown, [revision('b', at), revision('c', at)]).map(({ id }) => id)).toEqual([
            'c',
            'b',
            'a',
        ]);
    });
});

it('names an Occurrence’s members in review', () => {
    const added = {
        position: 0,
        id: 'new',
        start: '2025-09',
        end: '2025-10',
        members: [
            { kind: 'walk_through', id: 'maze', name: 'Crypt' },
            { kind: 'shop', id: 'shop', name: 'Pumpkin Patch' },
        ],
    };

    const [field] = recordReviews.event.fields({ occurrences: { added: [added] } }, null);

    expect(field.rows[0].proposed).toBe('September 2025 to October 2025: Crypt, Pumpkin Patch');
});

describe('skippedFieldNames', () => {
    it('counts the Areas skipped one by one', () => {
        expect(skippedFieldNames('park', ['areas.a'])).toBe('1 Area');
        expect(skippedFieldNames('park', ['country', 'areas.a', 'areas.b'])).toBe('Country, 2 Areas');
    });

    it('names the whole field for Revisions Accepted before Areas were judged one by one', () => {
        expect(skippedFieldNames('park', ['areas', 'name_history'])).toBe('Areas, Name History');
    });
});
