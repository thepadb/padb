import { describe, expect, it } from 'vitest';
import type { AreaResource, RideSummaryResource } from '@/generated/types';
import { recordReviews } from '@/lib/review';
import { categoryName, formatHeightCm, groupRidesByArea, rideUrl } from '@/lib/ride';

describe('ride helpers', () => {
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
