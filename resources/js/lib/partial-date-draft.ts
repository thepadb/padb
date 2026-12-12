// A Partial Date being picked a part at a time: a year, then a month, then a day, with every change undoable.
// Whatever has been picked so far is a Partial Date, never padded. See ADR 0010
import { formatPartialDate, type PartialDate, parsePartialDate, utcDate } from './partial-date';

export type DatePart = 'year' | 'month' | 'day';

type Parts = { year?: number; month?: number; day?: number };

export type PartialDateDraft = {
    readonly parts: Parts;
    /** Earlier parts, latest last, for Undo */
    readonly history: ReadonlyArray<Parts>;
};

const order: ReadonlyArray<DatePart> = ['year', 'month', 'day'];

/** A draft holding `value`, or nothing if it is null or not a Partial Date. */
export function startDraft(value: PartialDate | null): PartialDateDraft {
    return { parts: (value && parsePartialDate(value)) || {}, history: [] };
}

/** The Partial Date picked so far, at its own precision, or null before a year. */
export function draftValue({ parts }: PartialDateDraft): PartialDate | null {
    return parts.year === undefined ? null : formatPartialDate({ ...parts, year: parts.year });
}

/** The part to pick next; a day once a month is picked, even if one already is. */
export function draftLevel({ parts }: PartialDateDraft): DatePart {
    return parts.year === undefined ? 'year' : parts.month === undefined ? 'month' : 'day';
}

/** The year picked, or else the latest one picked before it was removed; undefined if none ever was. */
export function lastYear({ parts, history }: PartialDateDraft): number | undefined {
    return [parts, ...[...history].reverse()].find(earlier => earlier.year !== undefined)?.year;
}

/** Keeps the parts coarser than `part`, dropping it and anything finer. */
function coarserThan(parts: Parts, part: DatePart): Parts {
    const kept: Parts = {};
    for (const coarser of order.slice(0, order.indexOf(part))) kept[coarser] = parts[coarser];
    return kept;
}

function change(draft: PartialDateDraft, parts: Parts): PartialDateDraft {
    const same = order.every(part => draft.parts[part] === parts[part]);
    return same ? draft : { parts, history: [...draft.history, draft.parts] };
}

/** Picks `part` as `n`, dropping anything finer; picking the picked day again removes it. */
export function choose(draft: PartialDateDraft, part: DatePart, n: number): PartialDateDraft {
    if (part === 'day' && draft.parts.day === n) return remove(draft, 'day');
    return change(draft, { ...coarserThan(draft.parts, part), [part]: n });
}

/** Removes `part` and anything finer. */
export function remove(draft: PartialDateDraft, part: DatePart): PartialDateDraft {
    return change(draft, coarserThan(draft.parts, part));
}

export function clear(draft: PartialDateDraft): PartialDateDraft {
    return change(draft, {});
}

/** Goes back to the parts before the last change, if there was one. */
export function undo(draft: PartialDateDraft): PartialDateDraft {
    const previous = draft.history.at(-1);
    return previous ? { parts: previous, history: draft.history.slice(0, -1) } : draft;
}

/** The weekday `month` starts on in `year`, counting from Monday as 0, as en-GB does. */
export function firstWeekday(year: number, month: number): number {
    return (utcDate(year, month).getUTCDay() + 6) % 7;
}
