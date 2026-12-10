// The browse tree beside the sheet. For now it has one level, Parks; Country, Destination and Ride
// levels join with their own specs. See docs/agents/design.md and ADR 0009
import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { LoaderIcon } from 'lucide-react';
import type * as React from 'react';
import { createContext, useContext, useRef } from 'react';
import { touchHeight } from '@/components/text';
import type { ParkPageResource, ParkResource, SharedProps } from '@/generated/types';
import { fetchParksPage, parkUrl } from '@/lib/park';
import { useHydrated } from '@/lib/use-hydrated';
import { usePages } from '@/lib/use-pages';

type TreePark = Pick<ParkResource, 'id' | 'name'>;

const treeRow = cn(
    touchHeight,
    'flex min-w-0 items-center rounded-md px-2 py-1 text-sm hover:bg-muted aria-[current=page]:bg-accent aria-[current=page]:text-accent-foreground',
);

/** The Park on the sheet, from its Inertia page props, so the tree needs no fetch of its own to show it. */
function useViewedPark(): TreePark | undefined {
    const props = usePage<SharedProps & { park?: ParkResource }>().props;
    return props.park ? { id: props.park.id, name: props.park.name } : undefined;
}

function useTreePages(firstPage: ParkPageResource | null) {
    return usePages<TreePark>({
        firstPage: firstPage && { items: firstPage.parks, next: firstPage.next },
        fetchPage: async after => {
            const page = await fetchParksPage(after);
            return page && { items: page.items, next: page.next };
        },
        announce: count => `${count} more ${count === 1 ? 'Park' : 'Parks'} loaded.`,
    });
}

const TreePages = createContext<ReturnType<typeof useTreePages> | null>(null);

/**
 * The tree's Parks, starting from the first page, which the server renders with the page. Shared by every
 * `BrowseTree` within, so the one beside the sheet and the one in Browse show the same Parks.
 */
export function BrowseTreePages({
    firstPage,
    children,
}: {
    firstPage: ParkPageResource | null;
    children: React.ReactNode;
}) {
    return <TreePages.Provider value={useTreePages(firstPage)}>{children}</TreePages.Provider>;
}

/** The tree, showing the Parks of the `BrowseTreePages` it is within. */
export function BrowseTree({ onSelect }: { onSelect?: () => void }) {
    const pages = useContext(TreePages);
    if (!pages) throw new Error('BrowseTree must be within BrowseTreePages');
    const list = useRef<HTMLUListElement>(null);
    const hydrated = useHydrated();
    const viewed = useViewedPark();
    const { items: parks, hasMore, loading, failed, announcement, load } = pages;
    // Parks come oldest first, so one not loaded yet belongs after the gap "Load more" fills
    const pinned = viewed && !parks.some(park => park.id === viewed.id) ? viewed : undefined;

    const row = (park: TreePark) => (
        <li key={park.id}>
            <Link
                href={parkUrl(park)}
                onClick={onSelect}
                // Matched by ID, so a link without the slug still highlights its Park
                aria-current={park.id === viewed?.id ? 'page' : undefined}
                className={treeRow}
            >
                <span className="truncate">{park.name}</span>
            </Link>
        </li>
    );

    return (
        <nav aria-label="Browse" className="p-3 text-sm">
            <ul aria-label="Parks" ref={list} className="space-y-px">
                {parks.map(row)}
                {pinned && (
                    <>
                        <li aria-hidden="true" className="px-2 text-muted-foreground">
                            ⋯
                        </li>
                        {row(pinned)}
                    </>
                )}
            </ul>
            {parks.length === 0 && !hasMore && <p className="px-2 py-1 text-muted-foreground">No Parks yet.</p>}
            <p role="status" className={failed ? 'px-2 py-1 text-destructive' : 'sr-only'}>
                {failed ? 'Parks could not be loaded.' : announcement}
            </p>
            {/* Only once hydrated: pressed before then, it would do nothing */}
            {hydrated && hasMore && (
                <button
                    type="button"
                    onClick={() => load(list.current)}
                    // Not `disabled`, which would drop focus while the page loads
                    aria-disabled={loading}
                    className={cn(
                        touchHeight,
                        'mt-1 flex items-center gap-2 rounded-md px-2 py-1 text-primary hover:bg-muted aria-disabled:text-muted-foreground',
                    )}
                >
                    {loading && <LoaderIcon aria-hidden="true" className="size-3.5 animate-spin" />}
                    {failed ? 'Try again' : 'Load more'}
                </button>
            )}
        </nav>
    );
}
