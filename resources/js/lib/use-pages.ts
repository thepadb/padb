// "Load more" paging over the API's forward cursors, shared by the browse tree and the Parks list
import { useState } from 'react';
import { flushSync } from 'react-dom';

/** One page of records and the cursor for the next; `next` is null on the last page. */
export type Page<T> = { items: Array<T>; next: string | null };

/**
 * Records from a first page the server rendered, with `load` to append the next. `fetchPage` gives null when a page
 * cannot be fetched, which leaves `failed` set until a try succeeds. When the last page arrives (or every page with
 * `focusOnAppend`), focus moves to the
 * first record it brought in the `list` given to `load`, since the button that had it goes: the first match of
 * `focusable` from there on, links by default.
 */
export function usePages<T extends { id: string }>({
    firstPage,
    fetchPage,
    announce,
    focusable = 'a',
    focusOnAppend = false,
    excludeId,
}: {
    firstPage: Page<T> | null | undefined;
    fetchPage: (after: string | undefined) => Promise<Page<T> | null>;
    announce: (count: number) => string;
    /** A selector matching one element per record, e.g. `li` for records without links */
    focusable?: string;
    focusOnAppend?: boolean;
    excludeId?: string;
}) {
    const [items, setItems] = useState(firstPage?.items ?? []);
    // The page `load` asks for: a cursor, undefined for the first page, or null once all are in
    const [cursor, setCursor] = useState<string | null | undefined>(firstPage ? firstPage.next : undefined);
    const [loading, setLoading] = useState(false);
    const [failed, setFailed] = useState(firstPage === null);
    const [announcement, setAnnouncement] = useState('');
    if (cursor === undefined && firstPage) {
        setItems(firstPage.items);
        setCursor(firstPage.next);
        setFailed(false);
    } else if (excludeId && items.some(item => item.id === excludeId)) {
        setItems(items.filter(item => item.id !== excludeId));
    }

    async function load(list: HTMLElement | null) {
        if (cursor === null || loading) return;
        setLoading(true);
        const page = await fetchPage(cursor).catch(() => null);
        setLoading(false);
        setFailed(page === null);
        if (!page) return;
        const shown = items.length;
        // Rendered at once, so focus moves in the same task the button goes in, before a dialog's focus trap,
        // e.g. Browse's, finds focus lost and takes it itself
        flushSync(() => {
            setItems(previous => [...previous, ...page.items.filter(item => !previous.some(p => p.id === item.id))]);
            setCursor(page.next);
            setAnnouncement(announce(page.items.length));
        });
        if (focusOnAppend || !page.next) {
            list?.querySelectorAll<HTMLElement>(focusable)[shown]?.focus();
        }
    }

    return { items, hasMore: cursor !== null, loading, failed, announcement, load };
}
