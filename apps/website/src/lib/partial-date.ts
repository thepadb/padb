// Partial Dates: dates known only to year, month or day precision, as reduced-precision ISO 8601, never padded.
// See ADR 0010

/** A Partial Date as the API reads and writes it: `"1994"`, `"1994-07"` or `"1994-07-04"`. */
export type PartialDate = string;

/** A Partial Date's parts: a year, and a month and day when known. */
export type PartialDateParts = { year: number; month?: number; day?: number };

/** The years a Partial Date can have, as the API accepts them: four digits, from year 1. */
export const earliestYear = 1;
export const latestYear = 9999;

/** A UTC Date for the day, so time zones never move it. Months and days past their ends roll over, as Date's do. */
export function utcDate(year: number, month = 1, day = 1): Date {
    const date = new Date(0);
    // All at once, as Date.UTC reads years 0 to 99 as 1900 to 1999
    date.setUTCFullYear(year, month - 1, day);
    return date;
}

/** How many days `month` (1 to 12) has in `year`. */
export function daysIn(year: number, month: number): number {
    return utcDate(year, month + 1, 0).getUTCDate();
}

/** The parts of `value` if it is a Partial Date the API would accept, else null. */
export function parsePartialDate(value: string): PartialDateParts | null {
    const match = /^(\d{4})(?:-(\d{2})(?:-(\d{2}))?)?$/.exec(value);
    if (!match) return null;
    const [year, month, day] = match.slice(1).map(part => (part === undefined ? undefined : Number(part)));
    if (year === undefined || year < earliestYear) return null;
    if (month === undefined) return { year };
    if (month < 1 || month > 12) return null;
    if (day === undefined) return { year, month };
    if (day < 1 || day > daysIn(year, month)) return null;
    return { year, month, day };
}

/** Writes the parts as a Partial Date at their own precision; a day without a month is dropped. */
export function formatPartialDate({ year, month, day }: PartialDateParts): PartialDate {
    const pad = (n: number, width: number) => String(n).padStart(width, '0');
    if (month === undefined) return pad(year, 4);
    if (day === undefined) return `${pad(year, 4)}-${pad(month, 2)}`;
    return `${pad(year, 4)}-${pad(month, 2)}-${pad(day, 2)}`;
}

const monthFormats = {
    long: new Intl.DateTimeFormat('en-GB', { month: 'long', timeZone: 'UTC' }),
    short: new Intl.DateTimeFormat('en-GB', { month: 'short', timeZone: 'UTC' }),
};

/** A month (1 to 12) in English, e.g. `July`, or `Jul` short. */
export function monthName(month: number, width: keyof typeof monthFormats = 'long'): string {
    return monthFormats[width].format(utcDate(2000, month));
}

const partialDateFormats = [
    new Intl.DateTimeFormat('en-GB', { year: 'numeric', timeZone: 'UTC' }),
    new Intl.DateTimeFormat('en-GB', { year: 'numeric', month: 'long', timeZone: 'UTC' }),
    new Intl.DateTimeFormat('en-GB', { year: 'numeric', month: 'long', day: 'numeric', timeZone: 'UTC' }),
];

/** A Partial Date in English at its own precision, never padded; anything else comes back as it is. */
export function partialDateName(date: PartialDate): string {
    const parts = parsePartialDate(date);
    if (!parts) return date;
    const precision = parts.day === undefined ? (parts.month === undefined ? 0 : 1) : 2;
    return partialDateFormats[precision].format(utcDate(parts.year, parts.month, parts.day));
}
