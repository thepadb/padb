import { show } from '@/generated/routes/events';
import type { MemberKind, OccurrenceResource, Season } from '@/generated/types';
import { partialDateName } from './partial-date';

export const seasonNames = {
    halloween: 'Halloween',
    christmas: 'Christmas',
    easter: 'Easter',
    spring: 'Spring',
    summer: 'Summer',
    autumn: 'Autumn',
    winter: 'Winter',
} satisfies Record<Season, string>;

export const memberKindNames = {
    ride: 'Rides',
    show: 'Shows',
    meet_and_greet: 'Meet & Greets',
    walk_through: 'Walk-throughs',
    restaurant: 'Restaurants',
    shop: 'Shops',
} satisfies Record<MemberKind, string>;

export function occurrenceDates({ start, end }: Pick<OccurrenceResource, 'start' | 'end'>): string {
    return end ? `${partialDateName(start)} to ${partialDateName(end)}` : `From ${partialDateName(start)}, no end date`;
}

export function eventUrl({ id }: { id: string }): string {
    return show.url({ event: id });
}
