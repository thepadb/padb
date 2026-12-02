// Saving a Park's facts from its sheet: what the API's refusals mean for each fact and entry, and how a change adds to
// or corrects a history. See ADR 0018
import type { Status, StatusHistoryEntry } from '@padb/api-client';
import type { PartialDate } from '@/lib/partial-date';

/** A Park's facts a save can be refused for, each shown beside its field. */
type Fact = 'name' | 'country' | 'status' | 'began' | 'areas';

/** The lists a save refuses entries of by position. */
const lists = ['areas', 'status_history', 'name_history'] as const;
export type List = (typeof lists)[number];

/** One field of one entry of a list, as the API's refusals name it, e.g. `areas[2].name`. */
export type EntryPath = `${List}[${number}].${string}`;

/**
 * Why a save was refused: beside the fact at fault, and the entry too when the refusal names one, or as a failure of
 * the whole save.
 */
export type ParkErrors = Partial<Record<Fact | 'failure', string>> & { [path: EntryPath]: string } & {
    /** Set when the Contributor must accept the current contributor terms before saving. See ADR 0013 */
    code?: 'terms_outdated';
};

/** Whether a save was refused because the Contributor is on old contributor terms. */
export function termsOutdated(errors: ParkErrors): boolean {
    return errors.code === 'terms_outdated';
}

/** How a history changed: an entry was added after the others, or the last one was wrong. */
export type HistoryChange = 'add' | 'fix';

/** The fact a refused field's path (e.g. `name_history[0].name`) belongs to. */
const facts: Array<[RegExp, Fact]> = [
    [/^name_history\b/, 'name'],
    [/^country$/, 'country'],
    [/^status_history\[\d+\]\.began$/, 'began'],
    [/^status_history\b/, 'status'],
    [/^areas\b/, 'areas'],
];

/** What people are told for refusals the API words for programs, by fact. */
const reworded: Partial<Record<Fact, [RegExp, string]>> = {
    name: [/needs a name$/, 'Enter the Park’s name.'],
    country: [/is not an ISO 3166-1 alpha-2 country code$/, 'Choose the Park’s country.'],
    areas: [/needs a name$/, 'Enter the Area’s name.'],
};

/** Where to show why the API answered `status` with `error`: beside the fact at fault, or as a failure of the save. */
export function saveErrors(status: number, error: { error: string; code?: string | null } | undefined): ParkErrors {
    if (status === 401) return { failure: 'Sign in again, then save.' };
    if (!error || status >= 500) return { failure: 'Something went wrong. Try again.' };
    if (status === 403 && error.code === 'terms_outdated') return { failure: error.error, code: 'terms_outdated' };
    // Refused bodies are worded `path: message`
    const [, path, message] = /^([\w.[\]]+): (.*)$/s.exec(error.error) ?? [];
    const fact = path ? facts.find(([pattern]) => pattern.test(path))?.[1] : undefined;
    if (!fact) return { failure: error.error };
    const [pattern, words] = reworded[fact] ?? [];
    const shown = (pattern?.test(message) && words) || message;
    // An entry's own field, e.g. `areas[2].name`, as well as its fact
    return isEntryPath(path) ? { [fact]: shown, [path]: shown } : { [fact]: shown };
}

function isEntryPath(path: string): path is EntryPath {
    const [, list] = /^(\w+)\[\d+\]\.\w+$/.exec(path) ?? [];
    return lists.some(known => known === list);
}

/** `history` once `entry` is added after the others, or replaces the last entry. */
export function historyAfter<T>(history: ReadonlyArray<T>, change: HistoryChange, entry: T): Array<T> {
    return change === 'add' ? [...history, entry] : [...history.slice(0, -1), entry];
}

/** A Status History entry while it is edited, before a Status is chosen for it. */
export type StatusDraft = { status: Status | null; began: PartialDate | null };

/** `drafts` as the Status History to save, or a Status asked for beside each entry without one, and beside the Status. */
export function statusHistoryOf(
    drafts: ReadonlyArray<StatusDraft>,
): { history: Array<StatusHistoryEntry> } | { errors: ParkErrors } {
    const history = drafts.flatMap(({ status, began }) => (status ? [{ status, began }] : []));
    if (history.length === drafts.length) return { history };
    const words = 'Choose a Status.';
    const missing = drafts.flatMap(({ status }, index) => (status ? [] : [[`status_history[${index}].status`, words]]));
    return { errors: { status: words, ...Object.fromEntries(missing) } };
}
