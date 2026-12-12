import { describe, expect, it } from 'vitest';
import {
    choose,
    type DatePart,
    clear,
    draftLevel,
    draftValue,
    firstWeekday,
    lastYear,
    remove,
    startDraft,
    undo,
} from './partial-date-draft';

const picked = (...steps: ReadonlyArray<readonly [DatePart, number]>) =>
    steps.reduce((draft, [part, n]) => choose(draft, part, n), startDraft(null));

describe('a Partial Date draft', () => {
    it('starts from a Partial Date at its own precision', () => {
        expect(draftValue(startDraft('1994'))).toBe('1994');
        expect(draftValue(startDraft('1994-07'))).toBe('1994-07');
        expect(draftValue(startDraft('1994-07-04'))).toBe('1994-07-04');
        expect(draftValue(startDraft(null))).toBeNull();
    });

    it('starts empty from anything that is not a Partial Date', () => {
        expect(draftValue(startDraft('1994-13'))).toBeNull();
        expect(draftValue(startDraft('1994-02-30'))).toBeNull();
    });

    it.each([
        [[['year', 1994]], '1994'],
        [
            [
                ['year', 1994],
                ['month', 7],
            ],
            '1994-07',
        ],
        [
            [
                ['year', 1994],
                ['month', 7],
                ['day', 4],
            ],
            '1994-07-04',
        ],
    ] as const)('gives the precision chosen to', (steps, value) => {
        expect(draftValue(picked(...steps))).toBe(value);
    });

    it('never pads a year to a full date, and keeps four digits', () => {
        expect(draftValue(picked(['year', 79]))).toBe('0079');
        expect(draftValue(startDraft('0079'))).toBe('0079');
    });

    it('asks for the next part down until a day is chosen', () => {
        expect(draftLevel(startDraft(null))).toBe('year');
        expect(draftLevel(picked(['year', 1994]))).toBe('month');
        expect(draftLevel(picked(['year', 1994], ['month', 7]))).toBe('day');
        expect(draftLevel(picked(['year', 1994], ['month', 7], ['day', 4]))).toBe('day');
    });

    it('choosing another day replaces the day', () => {
        expect(draftValue(picked(['year', 1994], ['month', 7], ['day', 4], ['day', 9]))).toBe('1994-07-09');
    });

    it('choosing the chosen day again removes it', () => {
        expect(draftValue(picked(['year', 1994], ['month', 7], ['day', 4], ['day', 4]))).toBe('1994-07');
    });

    it.each([
        ['day', '1994-07'],
        ['month', '1994'],
        ['year', null],
    ] as const)('removing the %s removes it and anything finer', (part, value) => {
        expect(draftValue(remove(startDraft('1994-07-04'), part))).toBe(value);
    });

    it('clears to no date', () => {
        expect(draftValue(clear(startDraft('1994-07-04')))).toBeNull();
    });

    it('undoes each change in turn, back to where it started', () => {
        let draft = picked(['year', 1994], ['month', 7]);
        draft = clear(draft);
        expect(draftValue(undo(draft))).toBe('1994-07');
        expect(draftValue(undo(undo(draft)))).toBe('1994');
        expect(draftValue(undo(undo(undo(draft))))).toBeNull();
    });

    it('undoes a removal', () => {
        expect(draftValue(undo(remove(startDraft('1994-07-04'), 'month')))).toBe('1994-07-04');
    });

    it('has nothing to undo until something changes', () => {
        const draft = startDraft('1994');
        expect(draft.history).toEqual([]);
        expect(clear(clear(draft)).history).toHaveLength(1);
        expect(undo(draft)).toBe(draft);
    });
});

describe('the last year', () => {
    it('is the year picked', () => {
        expect(lastYear(startDraft('1994-07'))).toBe(1994);
    });

    it('is the year before it was removed or cleared', () => {
        expect(lastYear(clear(picked(['year', 1994], ['year', 2001])))).toBe(2001);
    });

    it('is undefined if no year was ever picked', () => {
        expect(lastYear(startDraft(null))).toBeUndefined();
    });
});

describe('the first weekday of a month', () => {
    it.each([
        [2026, 6, 0],
        [2026, 11, 6],
        [1994, 7, 4],
    ])('in %i, month %i starts %i days after Monday', (year, month, weekday) => {
        expect(firstWeekday(year, month)).toBe(weekday);
    });
});
