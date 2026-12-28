import { describe, expect, it } from 'vitest';
import type { AreaResource, RideSummaryResource } from '@/generated/types';
import { recordReviews } from '@/lib/review';
import { categoryName, copyRideModelStats, formatHeightCm, groupRidesByArea, rideUrl } from '@/lib/ride';

describe('ride helpers', () => {
    it('copies only editable stats into a new form state', () => {
        const form = Object.freeze({
            name: 'Nemesis',
            park: 'park',
            area: 'area',
            manufacturer: 'maker',
            category: 'flat' as const,
            minHeight: '100',
            maxHeight: '190',
        });
        const model = {
            name: 'Inverted Coaster',
            category: 'coaster' as const,
            min_height_cm: 120,
            max_height_cm: 200,
        };
        const copied = copyRideModelStats(form, model);
        expect(copied).toEqual({ ...form, category: 'coaster', minHeight: '120', maxHeight: '200' });
        copied.category = 'flat';
        copied.minHeight = '130';
        copied.maxHeight = '195';
        expect(copied).toMatchObject({ category: 'flat', minHeight: '130', maxHeight: '195' });
        expect(model.min_height_cm).toBe(120);
        expect(form.minHeight).toBe('100');
    });

    it('copies unspecified model stats as blank fields', () => {
        const form = { category: 'water' as const, minHeight: '100', maxHeight: '190' };
        expect(copyRideModelStats(form, { category: null, min_height_cm: null, max_height_cm: null })).toEqual({
            category: null,
            minHeight: '',
            maxHeight: '',
        });
    });

    it('renders a Ride Model reference by name in Ride reviews', () => {
        const change = { ride_model: { from: { id: 'old', name: 'Old Model' }, to: null } };
        expect(recordReviews.ride.fields(change, { ride_model: { id: 'live', name: 'Current Model' } })).toEqual([
            {
                key: 'ride_model',
                rows: [{ key: 'ride_model', before: 'Old Model', proposed: null }],
                current: 'Current Model',
            },
        ]);
    });

    it('renders Ride Model creation stats without a current record', () => {
        const review = recordReviews.ride_model;
        expect(review.recordUrl({ id: 'model', name: 'Example' })).toBe('/ride-models/model');
        expect(review.fields({ category: { from: null, to: 'water' } }, null)).toEqual([
            { key: 'category', rows: [{ key: 'category', before: null, proposed: 'Water Ride' }], current: null },
        ]);
        expect(review.fields({}, null)).toEqual([]);
    });
    it('formats categories, heights and urls', () => {
        expect(categoryName('coaster')).toBe('Roller Coaster');
        expect(categoryName('transport')).toBe('Transport Ride');
        expect(formatHeightCm(140)).toBe('140 cm');
        expect(formatHeightCm(null)).toBeNull();
        expect(rideUrl({ id: '0195a000-0000-7000-8000-000000000001' })).toBe(
            '/rides/0195a000-0000-7000-8000-000000000001',
        );
    });

    it('groups Rides by Area in the Park Area order with unassigned Rides last', () => {
        const areas: Array<AreaResource> = [
            { id: 'area-a', name: 'Forbidden Valley' },
            { id: 'area-empty', name: 'Empty Area' },
            { id: 'area-b', name: 'X-Sector' },
        ];
        const rides: Array<RideSummaryResource> = [
            { id: 'r1', name: 'Oblivion', category: 'coaster', area_id: 'area-b', status: 'operating' },
            { id: 'r2', name: 'Skyride', category: 'transport', area_id: null, status: null },
            { id: 'r3', name: 'Nemesis', category: 'coaster', area_id: 'area-a', status: 'operating' },
            { id: 'r4', name: 'Galactica', category: 'coaster', area_id: 'area-a', status: 'operating' },
        ];
        const groups = groupRidesByArea(areas, rides);
        expect(groups.map(group => group.area?.name ?? null)).toEqual(['Forbidden Valley', 'X-Sector', null]);
        expect(groups[0].rides.map(ride => ride.name)).toEqual(['Nemesis', 'Galactica']);
        expect(groups[1].rides.map(ride => ride.name)).toEqual(['Oblivion']);
        expect(groups[2].rides.map(ride => ride.name)).toEqual(['Skyride']);
    });

    it('formats Ride Revision changes for Review', () => {
        const fields = recordReviews.ride.fields(
            {
                name: { from: null, to: 'Nemesis' },
                park: { from: null, to: { id: 'p1', name: 'Alton Towers' } },
                category: { from: null, to: 'coaster' },
                area: { from: null, to: { id: 'a1', name: 'Forbidden Valley' } },
                min_height_cm: { from: null, to: 140 },
            },
            null,
        );
        expect(fields.map(field => field.key)).toEqual(['name', 'park', 'category', 'area', 'min_height_cm']);
        expect(fields[2].rows[0].proposed).toBe('Roller Coaster');
        expect(fields[4].rows[0].proposed).toBe('140 cm');
    });

    it('shows the former and proposed Manufacturer in Review', () => {
        const fields = recordReviews.ride.fields(
            { manufacturer: { from: { id: 'm1', name: 'First Foundry' }, to: null } },
            null,
        );
        expect(fields).toEqual([
            {
                key: 'manufacturer',
                rows: [{ key: 'manufacturer', before: 'First Foundry', proposed: null }],
                current: null,
            },
        ]);
    });
});
