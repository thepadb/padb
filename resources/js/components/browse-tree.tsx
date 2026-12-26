// The browse tree beside the sheet.
// See docs/agents/design.md and ADR 0009
import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { ChevronRightIcon, LoaderIcon } from 'lucide-react';
import type * as React from 'react';
import { createContext, useContext, useId, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { touchHeight } from '@/components/text';
import { Button } from '@/components/ui/button';
import {
    events as browseEvents,
    meet_and_greets as browseMeetAndGreets,
    parks as browseParks,
    restaurants as browseRestaurants,
    rides as browseRides,
    shops as browseShops,
    shows as browseShows,
    walk_throughs as browseWalkThroughs,
} from '@/generated/routes/browse';
import type {
    BrowsePark as TreePark,
    BrowseParkPage,
    EventShowProps,
    MeetAndGreetShowProps,
    ParkShowProps,
    RestaurantShowProps,
    RideShowProps,
    SharedProps,
    ShopShowProps,
    ShowShowProps,
    WalkThroughShowProps,
} from '@/generated/types';
import { countries, countryName } from '@/lib/country';
import { eventUrl } from '@/lib/event';
import { parkUrl } from '@/lib/park';
import { rideUrl } from '@/lib/ride';
import { meet_and_greetUrl, restaurantUrl, shopUrl, showUrl, walk_throughUrl } from '@/lib/simple-placed';
import { useHydrated } from '@/lib/use-hydrated';
import { usePages } from '@/lib/use-pages';

const treeRow = cn(
    touchHeight,
    'flex min-w-0 items-center rounded-md px-2 py-1 text-sm hover:bg-muted aria-[current=page]:bg-accent aria-[current=page]:text-accent-foreground',
);

type BrowseItem = { id: string; name: string };
type ItemPage = { items: Array<BrowseItem>; next: string | null };

const kinds = [
    { key: 'rides', flag: 'has_rides', singular: 'Ride', plural: 'Rides', url: rideUrl, browse: browseRides },
    { key: 'shows', flag: 'has_shows', singular: 'Show', plural: 'Shows', url: showUrl, browse: browseShows },
    {
        key: 'meet_and_greets',
        flag: 'has_meet_and_greets',
        singular: 'Meet & Greet',
        plural: 'Meet & Greets',
        url: meet_and_greetUrl,
        browse: browseMeetAndGreets,
    },
    {
        key: 'walk_throughs',
        flag: 'has_walk_throughs',
        singular: 'Walk-through',
        plural: 'Walk-throughs',
        url: walk_throughUrl,
        browse: browseWalkThroughs,
    },
    {
        key: 'restaurants',
        flag: 'has_restaurants',
        singular: 'Restaurant',
        plural: 'Restaurants',
        url: restaurantUrl,
        browse: browseRestaurants,
    },
    { key: 'shops', flag: 'has_shops', singular: 'Shop', plural: 'Shops', url: shopUrl, browse: browseShops },
    { key: 'events', flag: 'has_events', singular: 'Event', plural: 'Events', url: eventUrl, browse: browseEvents },
] as const;

type Kind = (typeof kinds)[number]['key'];
type ViewedChild = { kind: Kind; record: BrowseItem; firstPage?: ItemPage | null };

function kindPage(kind: Kind, page: { next: string | null } & Partial<Record<Kind, Array<BrowseItem>>>): ItemPage {
    return { items: page[kind] ?? [], next: page.next };
}

function useViewedRecords() {
    const { props, component } = usePage<
        SharedProps &
            Partial<
                ParkShowProps &
                    RideShowProps &
                    ShowShowProps &
                    MeetAndGreetShowProps &
                    WalkThroughShowProps &
                    RestaurantShowProps &
                    ShopShowProps &
                    EventShowProps
            >
    >();
    const ride = component === 'Rides/Show' ? props.ride : undefined;
    const show = component === 'Shows/Show' ? props.show : undefined;
    const meet_and_greet = component === 'MeetAndGreets/Show' ? props.meet_and_greet : undefined;
    const walk_through = component === 'WalkThroughs/Show' ? props.walk_through : undefined;
    const restaurant = component === 'Restaurants/Show' ? props.restaurant : undefined;
    const shop = component === 'Shops/Show' ? props.shop : undefined;
    const event = component === 'Events/Show' ? props.event : undefined;
    const park = component === 'Parks/Show' ? props.park : undefined;
    const child: ViewedChild | undefined = [
        ride && {
            kind: 'rides' as const,
            record: ride,
            firstPage: props.browse_rides && kindPage('rides', props.browse_rides),
        },
        show && {
            kind: 'shows' as const,
            record: show,
            firstPage: props.browse_shows && kindPage('shows', props.browse_shows),
        },
        meet_and_greet && {
            kind: 'meet_and_greets' as const,
            record: meet_and_greet,
            firstPage: props.browse_meet_and_greets && kindPage('meet_and_greets', props.browse_meet_and_greets),
        },
        walk_through && {
            kind: 'walk_throughs' as const,
            record: walk_through,
            firstPage: props.browse_walk_throughs && kindPage('walk_throughs', props.browse_walk_throughs),
        },
        restaurant && {
            kind: 'restaurants' as const,
            record: restaurant,
            firstPage: props.browse_restaurants && kindPage('restaurants', props.browse_restaurants),
        },
        shop && {
            kind: 'shops' as const,
            record: shop,
            firstPage: props.browse_shops && kindPage('shops', props.browse_shops),
        },
        event && {
            kind: 'events' as const,
            record: event,
            firstPage: props.browse_events && kindPage('events', props.browse_events),
        },
    ].find(item => item !== undefined);
    return {
        park:
            props.browse_park
            ?? (park && {
                id: park.id,
                name: park.name,
                country: park.country,
                has_rides: !!ride || !!props.rides?.length,
                has_shows: !!show || !!props.shows?.length,
                has_meet_and_greets: !!meet_and_greet || !!props.meet_and_greets?.length,
                has_walk_throughs: !!walk_through || !!props.walk_throughs?.length,
                has_restaurants: !!restaurant || !!props.restaurants?.length,
                has_shops: !!shop || !!props.shops?.length,
                has_events: !!event || !!props.events?.length,
            }),
        child,
        firstPage: props.browse_parks,
    };
}

async function fetchPage<T>(url: string): Promise<T | null> {
    const response = await fetch(url);
    return response.ok ? ((await response.json()) as T) : null;
}

type CountryPage = {
    open?: boolean;
    page?: BrowseParkPage;
    loading?: boolean;
    failed?: boolean;
    announcement?: string;
};

type TreePages = {
    codes: Array<string>;
    viewed: ReturnType<typeof useViewedRecords>;
    pages: Partial<Record<string, CountryPage>>;
    toggle: (code: string) => void;
    load: (code: string, list: HTMLUListElement | null) => Promise<void>;
};

const TreePages = createContext<TreePages | null>(null);

export function BrowseTreePages({ codes, children }: { codes: Array<string> | null; children: React.ReactNode }) {
    const viewed = useViewedRecords();
    const code = viewed.park?.country;
    const activeId = viewed.child?.record.id ?? viewed.park?.id;
    const firstPage = viewed.firstPage ?? undefined;
    const [active, setActive] = useState({ id: activeId, code });
    const [pages, setPages] = useState<TreePages['pages']>(() =>
        code ? { [code]: { open: true, page: firstPage } } : {},
    );
    if (activeId !== active.id || code !== active.code) {
        setActive({ id: activeId, code });
        if (code) {
            const parkId = viewed.park?.id;
            const nextPages: TreePages['pages'] = { ...pages };
            if (parkId) {
                for (const [otherCode, entry] of Object.entries(nextPages)) {
                    if (otherCode !== code && entry?.page?.parks.some(park => park.id === parkId)) {
                        nextPages[otherCode] = {
                            ...entry,
                            page: { ...entry.page, parks: entry.page.parks.filter(park => park.id !== parkId) },
                        };
                    }
                }
            }
            const country = nextPages[code];
            nextPages[code] = { ...country, open: true, page: country?.page ?? firstPage };
            setPages(nextPages);
        }
    }

    function update(code: string, change: CountryPage) {
        setPages(previous => ({ ...previous, [code]: { ...previous[code], ...change } }));
    }

    async function load(code: string, list: HTMLUListElement | null) {
        const country = pages[code];
        if (country?.loading || country?.page?.next === null) return;
        const after = country?.page?.next ?? undefined;
        update(code, { loading: true });
        const page = await fetchPage<BrowseParkPage>(browseParks.url({ query: { country: code, after } })).catch(
            () => null,
        );
        if (!page) {
            update(code, { loading: false, failed: true });
            return;
        }
        const previous = country?.page?.parks ?? [];
        const added = page.parks.filter(park => !previous.some(item => item.id === park.id));
        flushSync(() =>
            update(code, {
                page: { parks: [...previous, ...added], next: page.next },
                loading: false,
                failed: false,
                announcement: after ? `${added.length} more ${added.length === 1 ? 'Park' : 'Parks'} loaded.` : '',
            }),
        );
        if (!page.next && added.length) {
            list?.querySelectorAll<HTMLElement>('[data-browse-park]')[previous.length]?.focus();
        }
    }

    function toggle(code: string) {
        const country = pages[code];
        update(code, { open: !country?.open });
        if (!country?.open && !country?.page && !country?.failed) void load(code, null);
    }

    const listed = new Set(codes);
    if (code) listed.add(code);
    const ordered = countries.filter(country => listed.has(country.code)).map(country => country.code);
    return <TreePages.Provider value={{ codes: ordered, viewed, pages, toggle, load }}>{children}</TreePages.Provider>;
}

export function BrowseTree({ onSelect }: { onSelect?: () => void }) {
    const tree = useContext(TreePages);
    if (!tree) throw new Error('BrowseTree must be within BrowseTreePages');
    return (
        <nav aria-label="Browse" className="p-3 text-sm">
            <ul aria-label="Countries" className="space-y-px">
                {tree.codes.map(code => (
                    <CountryBranch key={code} code={code} tree={tree} onSelect={onSelect} />
                ))}
            </ul>
            {tree.codes.length === 0 && <p className="px-2 py-1 text-muted-foreground">No Parks yet.</p>}
        </nav>
    );
}

function CountryBranch({ code, tree, onSelect }: { code: string; tree: TreePages; onSelect?: () => void }) {
    const branch = useId();
    const list = useRef<HTMLUListElement>(null);
    const hydrated = useHydrated();
    const name = countryName(code);
    const { open = false, page, loading, failed, announcement } = tree.pages[code] ?? {};
    const activePark = tree.viewed.park;
    const parks = page?.parks.filter(park => park.id !== activePark?.id || activePark.country === code) ?? [];
    const hasMore = page?.next !== null;
    const viewed = activePark?.country === code ? tree.viewed : undefined;
    // Parks come oldest first, so one not loaded yet belongs after the gap "Load more" fills
    const pinned = viewed?.park && !parks.some(park => park.id === viewed.park?.id) ? viewed.park : undefined;

    const row = (park: TreePark) => {
        const currentPark = viewed?.park?.id === park.id ? viewed.park : undefined;
        const mergedPark = currentPark
            ? {
                  ...park,
                  name: currentPark.name,
                  has_rides: park.has_rides || currentPark.has_rides,
                  has_shows: park.has_shows || currentPark.has_shows,
                  has_meet_and_greets: park.has_meet_and_greets || currentPark.has_meet_and_greets,
                  has_walk_throughs: park.has_walk_throughs || currentPark.has_walk_throughs,
                  has_restaurants: park.has_restaurants || currentPark.has_restaurants,
                  has_shops: park.has_shops || currentPark.has_shops,
                  has_events: park.has_events || currentPark.has_events,
              }
            : park;
        return (
            <ParkRow
                key={park.id}
                park={mergedPark}
                current={!!currentPark && !viewed?.child}
                child={currentPark ? viewed?.child : undefined}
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
        <li>
            {hydrated ? (
                <Button
                    variant="ghost"
                    className={cn(touchHeight, 'group h-auto w-full justify-start gap-1.5 px-2 font-normal')}
                    aria-expanded={open}
                    aria-controls={branch}
                    onClick={() => tree.toggle(code)}
                >
                    <ChevronRightIcon aria-hidden="true" className="size-4 shrink-0 group-aria-expanded:rotate-90" />
                    <span className="truncate">{name}</span>
                </Button>
            ) : (
                <span className={treeRow}>{name}</span>
            )}
            <div id={branch} hidden={!open} className="ms-5 border-s ps-2">
                <ul aria-label={`Parks in ${name}`} ref={list} className="space-y-px">
                    {rows}
                </ul>
                {parks.length === 0 && !hasMore && <p className="px-2 py-1 text-muted-foreground">No Parks yet.</p>}
                <p role="status" className={failed ? 'px-2 py-1 text-destructive' : 'sr-only'}>
                    {failed ? 'Parks could not be loaded.' : announcement}
                </p>
                {hydrated && hasMore && (
                    <Button
                        variant="ghost"
                        onClick={() => tree.load(code, list.current)}
                        disabled={loading}
                        focusableWhenDisabled
                        className="mt-1 justify-start px-2 font-normal text-primary"
                    >
                        {loading && <LoaderIcon aria-hidden="true" className="size-3.5 animate-spin" />}
                        {failed ? 'Try again' : loading && !page ? 'Loading Parks' : 'Load more'}
                    </Button>
                )}
            </div>
        </li>
    );
}

function ParkRow({
    park,
    current,
    child,
    hydrated,
    onSelect,
}: {
    park: TreePark;
    current: boolean;
    child?: ViewedChild;
    hydrated: boolean;
    onSelect?: () => void;
}) {
    const branch = useId();
    const activeChildId = child?.record.id;
    const [open, setOpen] = useState(!!activeChildId);
    const [viewedChild, setViewedChild] = useState(activeChildId);
    if (activeChildId !== viewedChild) {
        setViewedChild(activeChildId);
        if (activeChildId) setOpen(true);
    }
    const hasContents = kinds.some(kind => park[kind.flag]);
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
                        {kinds
                            .filter(kind => park[kind.flag])
                            .map(kind => {
                                const viewed = child?.kind === kind.key ? child : undefined;
                                return (
                                    <KindBranch
                                        key={kind.key}
                                        parkName={park.name}
                                        plural={kind.plural}
                                        singular={kind.singular}
                                        current={viewed?.record}
                                        firstPage={viewed?.firstPage}
                                        itemUrl={kind.url}
                                        fetchKindPage={async after => {
                                            const page = await fetchPage<Parameters<typeof kindPage>[1]>(
                                                kind.browse.url({ park: park.id }, { query: { after } }),
                                            );
                                            return page && kindPage(kind.key, page);
                                        }}
                                        hydrated={hydrated}
                                        onSelect={onSelect}
                                    />
                                );
                            })}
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
