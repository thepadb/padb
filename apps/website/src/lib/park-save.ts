// Saving a Park's facts from its sheet: what the API's refusals mean for each fact, and how a rename or a fix changes
// its Name History. See ADR 0018
import type { NameHistoryEntry } from '@padb/api-client';

/** The facts a save can be refused for, each shown beside its field, and a failure of the whole save. */
export type ParkErrors = Partial<Record<'name' | 'country' | 'status' | 'began' | 'failure', string>>;

/** How a Park's name changed: it was renamed, or the last name was wrong. */
export type NameChange = 'renamed' | 'fix';

/** The fact a refused field's path (e.g. `name_history[0].name`) belongs to. */
const facts: Array<[RegExp, keyof ParkErrors]> = [
    [/^name_history\b/, 'name'],
    [/^country$/, 'country'],
    [/^status_history\[\d+\]\.began$/, 'began'],
    [/^status_history\b/, 'status'],
];

/** What people are told for refusals the API words for programs, by fact. */
const reworded: Partial<Record<keyof ParkErrors, [RegExp, string]>> = {
    name: [/needs a name$/, 'Enter the Park’s name.'],
    country: [/is not an ISO 3166-1 alpha-2 country code$/, 'Choose the Park’s country.'],
};

/** Where to show why the API answered `status` with `error`: beside the fact at fault, or as a failure of the save. */
export function saveErrors(status: number, error: { error: string; code?: string | null } | undefined): ParkErrors {
    if (status === 401) return { failure: 'Sign in again, then save.' };
    if (!error || status >= 500) return { failure: 'Something went wrong. Try again.' };
    // Refused bodies are worded `path: message`
    const [, path, message] = /^([\w.[\]]+): (.*)$/s.exec(error.error) ?? [];
    const fact = path ? facts.find(([pattern]) => pattern.test(path))?.[1] : undefined;
    if (!fact) return { failure: error.error };
    const [pattern, words] = reworded[fact] ?? [];
    return { [fact]: pattern?.test(message) ? words : message };
}

/** `history` once the Park was renamed to `entry`, or its last entry is corrected to `entry`. */
export function nameHistoryAfter(
    history: ReadonlyArray<NameHistoryEntry>,
    change: NameChange,
    entry: NameHistoryEntry,
): Array<NameHistoryEntry> {
    return change === 'renamed' ? [...history, entry] : [...history.slice(0, -1), entry];
}
