// A list's first page, kept until something elsewhere makes it stale, then loaded afresh when next shown
import { useState } from 'react';
import type { Page } from '@/lib/use-pages';

/**
 * `firstPage` until `markStale` is called; `refresh` then loads the first page afresh with `fetchFirst`, bumping
 * `version`, so a list keyed by it starts over. Left as it was, and still stale, if it can't be had, to be tried again
 * on the next `refresh`.
 */
export function useStaleList<T>(firstPage: Page<T> | null, fetchFirst: () => Promise<Page<T> | null>) {
    const [list, setList] = useState({ page: firstPage, version: 0 });
    const [stale, setStale] = useState(false);
    return {
        page: list.page,
        version: list.version,
        markStale: () => setStale(true),
        refresh: async () => {
            if (!stale) return;
            const page = await fetchFirst().catch(() => null);
            if (!page) return;
            setStale(false);
            setList(before => ({ page, version: before.version + 1 }));
        },
    };
}
