import { describe, expect, it } from 'vitest';
import { daysIn, formatPartialDate, monthName, parsePartialDate, partialDateName } from './partial-date';

describe('partialDateName', () => {
    it.each([
        ['1994', '1994'],
        ['1994-07', 'July 1994'],
        ['1994-07-04', '4 July 1994'],
    ])('names %s at its own precision', (date, name) => {
        expect(partialDateName(date)).toBe(name);
    });

    it('does not read years below 100 as 19xx', () => {
        expect(partialDateName('0079')).toBe('79');
    });

    it('gives back what is not a Partial Date as it is, rather than an invented date', () => {
        expect(partialDateName('1994-13')).toBe('1994-13');
    });
});

describe('parsePartialDate', () => {
    it.each([
        ['1994', { year: 1994 }],
        ['1994-07', { year: 1994, month: 7 }],
        ['1994-07-04', { year: 1994, month: 7, day: 4 }],
        ['0001', { year: 1 }],
        ['2024-02-29', { year: 2024, month: 2, day: 29 }],
    ])('reads %s at its own precision', (value, parts) => {
        expect(parsePartialDate(value)).toEqual(parts);
    });

    it.each([
        '',
        '94',
        '1994-7',
        '1994-07-4',
        '0000',
        '1994-00',
        '1994-13',
        '1994-07-00',
        '2023-02-29',
        '1994-07-32',
        '-994',
        '1994-07-04T00:00',
        ' 1994',
    ])('refuses %j, as the API would', value => {
        expect(parsePartialDate(value)).toBeNull();
    });
});

describe('formatPartialDate', () => {
    it.each([
        [{ year: 1994 }, '1994'],
        [{ year: 1994, month: 7 }, '1994-07'],
        [{ year: 1994, month: 7, day: 4 }, '1994-07-04'],
        [{ year: 79 }, '0079'],
    ])('writes %j at its own precision, never padded to a full date', (parts, value) => {
        expect(formatPartialDate(parts)).toBe(value);
    });

    it('ignores a day without a month', () => {
        expect(formatPartialDate({ year: 1994, day: 4 })).toBe('1994');
    });
});

describe('daysIn', () => {
    it.each([
        [2023, 2, 28],
        [2024, 2, 29],
        [1900, 2, 28],
        [2000, 2, 29],
        [79, 2, 28],
        [2024, 4, 30],
        [2024, 12, 31],
    ])('in %i, month %i has %i days', (year, month, days) => {
        expect(daysIn(year, month)).toBe(days);
    });
});

describe('monthName', () => {
    it('names a month in full or short, in English', () => {
        expect(monthName(7)).toBe('July');
        expect(monthName(9, 'short')).toBe('Sept');
    });
});
