import { expect, test } from 'vitest';
import { savedOn } from './revisions';

test('says the day it was saved, in UTC, so the server and the browser agree', () => {
    expect(savedOn('2026-12-03T23:50:00-01:00')).toBe('Saved 4 December 2026');
});
