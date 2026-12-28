import { show } from '@/generated/routes/events';
import type { Season } from '@/generated/types';

export const seasonNames = {
    halloween: 'Halloween',
    christmas: 'Christmas',
    easter: 'Easter',
    spring: 'Spring',
    summer: 'Summer',
    autumn: 'Autumn',
    winter: 'Winter',
} satisfies Record<Season, string>;

export function eventUrl({ id }: { id: string }): string {
    return show.url({ event: id });
}
