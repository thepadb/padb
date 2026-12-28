// The browse tree beside the sheet. Country and Destination levels join with their own specs.
// See docs/agents/design.md and ADR 0009
import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { ChevronRightIcon, LoaderIcon } from 'lucide-react';
import type * as React from 'react';
import { createContext, useContext, useId, useRef, useState } from 'react';
import { touchHeight } from '@/components/text';
import { Button } from '@/components/ui/button';
import { parks as browseParks, rides as browseRides, shows as browseShows } from '@/generated/routes/browse';
import type {
    BrowsePark as TreePark,
    BrowseParkPage,
    BrowseRidePage,
    BrowseShowPage,
    ParkShowProps,
    RideShowProps,
    SharedProps,
    ShowShowProps,
} from '@/generated/types';
import { parkUrl } from '@/lib/park';
import { rideUrl } from '@/lib/ride';
import { showUrl } from '@/lib/show';
import { useHydrated } from '@/lib/use-hydrated';
import { usePages } from '@/lib/use-pages';

const treeRow = cn(
    touchHeight,
    'flex min-w-0 items-center rounded-md px-2 py-1 text-sm hover:bg-muted aria-[current=page]:bg-accent aria-[current=page]:text-accent-foreground',
);

type BrowseItem = { id: string; name: string };
type ItemPage = { items: Array<BrowseItem>; next: string | null };

function useViewedRecords() {
    const { props, component } = usePage<SharedProps & Partial<ParkShowProps & RideShowProps & ShowShowProps>>();
    const ride = component === 'Rides/Show' ? props.ride : undefined;
    const show = component === 'Shows/Show' ? props.show : undefined;
    const park = ride?.park ?? show?.park ?? (component === 'Parks/Show' ? props.park : undefined);
    return {
        park:
            props.browse_park
            ?? (park && {
                id: park.id,
                name: park.name,
                has_rides: !!ride || !!props.rides?.length,
                has_shows: !!show || !!props.shows?.length,
            }),
        ride,
        rides:
            ride && props.browse_rides ? { items: props.browse_rides.rides, next: props.browse_rides.next } : undefined,
        show,
        shows:
            show && props.browse_shows ? { items: props.browse_shows.shows, next: props.browse_shows.next } : undefined,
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
        const mergedPark = currentPark
            ? {
                  ...park,
                  name: currentPark.name,
                  has_rides: park.has_rides || currentPark.has_rides,
                  has_shows: park.has_shows || currentPark.has_shows,
              }
            : park;
        return (
            <ParkRow
                key={park.id}
                park={mergedPark}
                current={!!currentPark && !viewed.ride && !viewed.show}
                ride={currentPark ? viewed.ride : undefined}
                ridesPage={currentPark ? viewed.rides : undefined}
                show={currentPark ? viewed.show : undefined}
                showsPage={currentPark ? viewed.shows : undefined}
                hydrated={hydrated}
                onSelect={onSelect}
            />
        );
    };

    const rows = parks.map(row);
    if (pinned) {
        rows.push(
            <li key="gap" aria-hidden="true" className="px-2 text-muted-foreground">
                ⋯
            </li>,
            row(pinned),
        );
    }

    return (
        <nav aria-label="Browse" className="p-3 text-sm">
            <ul aria-label="Parks" ref={list} className="space-y-px">
                {rows}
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
    ridesPage,
    show,
    showsPage,
    hydrated,
    onSelect,
}: {
    park: TreePark;
    current: boolean;
    ride?: BrowseItem;
    ridesPage?: ItemPage | null;
    show?: BrowseItem;
    showsPage?: ItemPage | null;
    hydrated: boolean;
    onSelect?: () => void;
}) {
    const branch = useId();
    const activeChildId = ride?.id ?? show?.id;
    const [open, setOpen] = useState(!!activeChildId);
    const [viewedChild, setViewedChild] = useState(activeChildId);
    if (activeChildId !== viewedChild) {
        setViewedChild(activeChildId);
        if (activeChildId) setOpen(true);
    }
    const hasContents = park.has_rides || park.has_shows;
    const expanded = hasContents && open;

    return (
        <li>
            <div className="flex items-center gap-1">
                {hydrated && hasContents && (
                    <Button
                        variant="ghost"
                        className={cn(touchHeight, 'group h-auto w-11 shrink-0 px-0 lg:w-7')}
                        aria-label={`Contents of ${park.name}`}
                        aria-expanded={expanded}
                        aria-controls={branch}
                        onClick={() => setOpen(!expanded)}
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
            {hasContents && (
                <div id={branch} hidden={!expanded} className="ms-5 border-s ps-2">
                    <ul aria-label={`Contents of ${park.name}`} className="space-y-px">
                        {park.has_rides && (
                            <KindBranch
                                parkName={park.name}
                                plural="Rides"
                                singular="Ride"
                                current={ride}
                                firstPage={ridesPage}
                                itemUrl={rideUrl}
                                fetchKindPage={async after => {
                                    const page = await fetchPage<BrowseRidePage>(
                                        browseRides.url({ park: park.id }, { query: { after } }),
                                    );
                                    return page && { items: page.rides, next: page.next };
                                }}
                                hydrated={hydrated}
                                onSelect={onSelect}
                            />
                        )}
                        {park.has_shows && (
                            <KindBranch
                                parkName={park.name}
                                plural="Shows"
                                singular="Show"
                                current={show}
                                firstPage={showsPage}
                                itemUrl={showUrl}
                                fetchKindPage={async after => {
                                    const page = await fetchPage<BrowseShowPage>(
                                        browseShows.url({ park: park.id }, { query: { after } }),
                                    );
                                    return page && { items: page.shows, next: page.next };
                                }}
                                hydrated={hydrated}
                                onSelect={onSelect}
                            />
                        )}
                    </ul>
                </div>
            )}
        </li>
    );
}

function KindBranch({
    parkName,
    plural,
    singular,
    current,
    firstPage,
    itemUrl,
    fetchKindPage,
    hydrated,
    onSelect,
}: {
    parkName: string;
    plural: string;
    singular: string;
    current?: BrowseItem;
    firstPage?: ItemPage | null;
    itemUrl: (item: BrowseItem) => string;
    fetchKindPage: (after?: string) => Promise<ItemPage | null>;
    hydrated: boolean;
    onSelect?: () => void;
}) {
    const list = useRef<HTMLUListElement>(null);
    const branch = useId();
    const [open, setOpen] = useState(!!current);
    const [viewedId, setViewedId] = useState(current?.id);
    if (current?.id !== viewedId) {
        setViewedId(current?.id);
        if (current) setOpen(true);
    }
    const { items, hasMore, loading, failed, announcement, load } = usePages<BrowseItem>({
        firstPage,
        fetchPage: fetchKindPage,
        announce: count => `${count} more ${count === 1 ? singular : plural} loaded.`,
    });
    const pinned = current && !items.some(item => item.id === current.id) ? current : undefined;
    const needsFirstPage = hasMore && items.length === 0 && !failed;
    const label = `${plural} at ${parkName}`;

    const row = (item: BrowseItem) => (
        <li key={item.id}>
            <Link
                href={itemUrl(item)}
                onClick={onSelect}
                aria-current={item.id === current?.id ? 'page' : undefined}
                className={treeRow}
            >
                <span className="truncate">{item.id === current?.id ? current.name : item.name}</span>
            </Link>
        </li>
    );

    return (
        <li>
            <div className="flex items-center gap-1">
                {hydrated ? (
                    <Button
                        variant="ghost"
                        className={cn(touchHeight, 'group h-auto w-full justify-start gap-1.5 px-2 font-normal')}
                        aria-label={label}
                        aria-expanded={open}
                        aria-controls={branch}
                        onClick={() => {
                            setOpen(!open);
                            if (!open && needsFirstPage) void load(null);
                        }}
                    >
                        <ChevronRightIcon
                            aria-hidden="true"
                            className="size-4 shrink-0 group-aria-expanded:rotate-90"
                        />
                        <span className="truncate">{plural}</span>
                    </Button>
                ) : (
                    <span className={cn(treeRow, 'flex-1 text-muted-foreground')}>{plural}</span>
                )}
            </div>
            <div id={branch} hidden={!open} className="ms-5 border-s ps-2">
                <ul aria-label={label} ref={list} className="space-y-px">
                    {items.map(row)}
                    {pinned && (
                        <>
                            <li aria-hidden="true" className="px-2 text-muted-foreground">
                                ⋯
                            </li>
                            {row(pinned)}
                        </>
                    )}
                </ul>
                {!hasMore && items.length === 0 && !current && (
                    <p className="px-2 py-1 text-muted-foreground">No {plural} yet.</p>
                )}
                <p role="status" className={failed ? 'px-2 py-1 text-destructive' : 'sr-only'}>
                    {failed ? `${plural} could not be loaded.` : announcement}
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
                        {failed ? 'Try again' : loading && needsFirstPage ? `Loading ${plural}` : 'Load more'}
                    </Button>
                )}
            </div>
        </li>
    );
}
