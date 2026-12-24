// The browse tree beside the sheet. Country and Destination levels join with their own specs.
// See docs/agents/design.md and ADR 0009
import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { ChevronRightIcon, LoaderIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import type * as React from 'react';
import { createContext, useContext, useId, useRef, useState } from 'react';
import { touchHeight } from '@/components/text';
import { parks as browseParks, rides as browseRides } from '@/generated/routes/browse';
import type {
    BrowsePark as TreePark,
    BrowseParkPage,
    BrowseRide,
    BrowseRidePage,
    ParkShowProps,
    RideShowProps,
    SharedProps,
} from '@/generated/types';
import { parkUrl } from '@/lib/park';
import { rideUrl } from '@/lib/ride';
import { useHydrated } from '@/lib/use-hydrated';
import { usePages } from '@/lib/use-pages';

const treeRow = cn(
    touchHeight,
    'flex min-w-0 items-center rounded-md px-2 py-1 text-sm hover:bg-muted aria-[current=page]:bg-accent aria-[current=page]:text-accent-foreground',
);

function useViewedRecords() {
    const { props, component } = usePage<SharedProps & Partial<ParkShowProps & RideShowProps>>();
    const ride = component === 'Rides/Show' ? props.ride : undefined;
    const park = ride?.park ?? (component === 'Parks/Show' ? props.park : undefined);
    return {
        park: park && { id: park.id, name: park.name, has_rides: !!ride || !!props.rides?.length },
        ride,
        rides: ride ? props.browse_rides : undefined,
    };
}

async function fetchPage<T>(url: string): Promise<T | null> {
    const response = await fetch(url);
    return response.ok ? ((await response.json()) as T) : null;
}

function useTreePages(firstPage: BrowseParkPage | null) {
    return usePages<TreePark>({
        firstPage: firstPage && { items: firstPage.parks, next: firstPage.next },
        fetchPage: async after => {
            const page = await fetchPage<BrowseParkPage>(browseParks.url({ query: { after } }));
            return page && { items: page.parks, next: page.next };
        },
        announce: count => `${count} more ${count === 1 ? 'Park' : 'Parks'} loaded.`,
        focusable: '[data-browse-park]',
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
    firstPage: BrowseParkPage | null;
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
    const viewed = useViewedRecords();
    const { items: parks, hasMore, loading, failed, announcement, load } = pages;
    // Parks come oldest first, so one not loaded yet belongs after the gap "Load more" fills
    const pinned = viewed.park && !parks.some(park => park.id === viewed.park?.id) ? viewed.park : undefined;

    const row = (park: TreePark) => {
        const currentPark = viewed.park?.id === park.id ? viewed.park : undefined;
        return (
            <ParkRow
                key={park.id}
                park={currentPark ?? park}
                current={!!currentPark && !viewed.ride}
                ride={currentPark ? viewed.ride : undefined}
                firstPage={currentPark ? viewed.rides : undefined}
                hydrated={hydrated}
                onSelect={onSelect}
            />
        );
    };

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
                <Button
                    variant="ghost"
                    onClick={() => load(list.current)}
                    // Focusable while disabled, so focus stays put while the page loads
                    disabled={loading}
                    focusableWhenDisabled
                    className="mt-1 justify-start px-2 font-normal text-primary"
                >
                    {loading && <LoaderIcon aria-hidden="true" className="size-3.5 animate-spin" />}
                    {failed ? 'Try again' : 'Load more'}
                </Button>
            )}
        </nav>
    );
}

function ParkRow({
    park,
    current,
    ride,
    firstPage,
    hydrated,
    onSelect,
}: {
    park: TreePark;
    current: boolean;
    ride?: BrowseRide;
    firstPage?: BrowseRidePage | null;
    hydrated: boolean;
    onSelect?: () => void;
}) {
    const list = useRef<HTMLUListElement>(null);
    const branch = useId();
    const [open, setOpen] = useState(!!ride);
    const [viewedRide, setViewedRide] = useState(ride?.id);
    if (ride?.id !== viewedRide) {
        setViewedRide(ride?.id);
        if (ride) setOpen(true);
    }
    const {
        items: rides,
        hasMore,
        loading,
        failed,
        announcement,
        load,
    } = usePages<BrowseRide>({
        firstPage: firstPage ? { items: firstPage.rides, next: firstPage.next } : firstPage,
        fetchPage: async after => {
            const page = await fetchPage<BrowseRidePage>(browseRides.url({ park: park.id }, { query: { after } }));
            return page && { items: page.rides, next: page.next };
        },
        announce: count => `${count} more ${count === 1 ? 'Ride' : 'Rides'} loaded.`,
    });
    const pinned = ride && !rides.some(item => item.id === ride.id) ? ride : undefined;
    const expanded = park.has_rides && open;
    const needsFirstPage = hasMore && rides.length === 0 && !failed;

    const row = (item: BrowseRide) => (
        <li key={item.id}>
            <Link
                href={rideUrl(item)}
                onClick={onSelect}
                aria-current={item.id === ride?.id ? 'page' : undefined}
                className={treeRow}
            >
                <span className="truncate">{item.id === ride?.id ? ride.name : item.name}</span>
            </Link>
        </li>
    );

    return (
        <li>
            <div className="flex items-center gap-1">
                {hydrated && park.has_rides && (
                    <Button
                        variant="ghost"
                        className={cn(touchHeight, 'group h-auto w-11 shrink-0 px-0 lg:w-7')}
                        aria-label={`Rides at ${park.name}`}
                        aria-expanded={expanded}
                        aria-controls={branch}
                        onClick={() => {
                            setOpen(!expanded);
                            if (!expanded && needsFirstPage) void load(null);
                        }}
                    >
                        <ChevronRightIcon aria-hidden="true" className="group-aria-expanded:rotate-90" />
                    </Button>
                )}
                <Link
                    href={parkUrl(park)}
                    onClick={onSelect}
                    aria-current={current ? 'page' : undefined}
                    data-browse-park
                    className={cn(treeRow, 'flex-1')}
                >
                    <span className="truncate">{park.name}</span>
                </Link>
            </div>
            <div id={branch} hidden={!expanded} className="ms-5 border-s ps-2">
                <ul aria-label={`Rides at ${park.name}`} ref={list} className="space-y-px">
                    {rides.map(row)}
                    {pinned && (
                        <>
                            <li aria-hidden="true" className="px-2 text-muted-foreground">
                                ⋯
                            </li>
                            {row(pinned)}
                        </>
                    )}
                </ul>
                {!hasMore && rides.length === 0 && !ride && (
                    <p className="px-2 py-1 text-muted-foreground">No Rides yet.</p>
                )}
                <p role="status" className={failed ? 'px-2 py-1 text-destructive' : 'sr-only'}>
                    {failed ? 'Rides could not be loaded.' : announcement}
                </p>
                {hydrated && hasMore && (
                    <Button
                        variant="ghost"
                        onClick={() => load(list.current)}
                        disabled={loading}
                        focusableWhenDisabled
                        className="mt-1 justify-start px-2 font-normal text-primary"
                    >
                        {loading && <LoaderIcon aria-hidden="true" className="size-3.5 animate-spin" />}
                        {failed ? 'Try again' : loading && needsFirstPage ? 'Loading Rides' : 'Load more'}
                    </Button>
                )}
            </div>
        </li>
    );
}
