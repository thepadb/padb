import { Link, router } from '@inertiajs/react';
import { cn } from 'cn';
import { LoaderIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Fragment, useId, useRef } from 'react';
import { Placeholder, StatusName } from '@/components/sheet';
import { pageHeading, quietNote } from '@/components/text';
import { index as parksIndex } from '@/generated/routes/parks';
import type { ParkResource, ParksIndexProps } from '@/generated/types';
import { countryGroups, countryName, flag } from '@/lib/country';
import { fetchParksPage, parkUrl } from '@/lib/park';
import { useHydrated } from '@/lib/use-hydrated';
import { type Page, usePages } from '@/lib/use-pages';

// A customisable select where supported: its picker takes the tokens, and each option its flag. Elsewhere a
// native select, which shows the same text
const countrySelect = cn(
    'h-11 w-full rounded-md border border-input bg-card px-2 sm:w-56 lg:h-9',
    '[appearance:base-select] [&::picker(select)]:[appearance:base-select]',
    '[&::picker(select)]:max-h-80 [&::picker(select)]:rounded-md [&::picker(select)]:border [&::picker(select)]:bg-card [&::picker(select)]:text-foreground [&::picker(select)]:shadow-md',
);
const countryOption =
    'flex items-center gap-2 px-2 py-1 hover:bg-muted checked:bg-accent checked:text-accent-foreground';
// Its countries sit further in than the rest, so the group's end shows
const countryGroup = 'text-muted-foreground [&_option]:pl-6 [&_option]:text-foreground';

export default function ParksIndex({ parks, next, country }: ParksIndexProps) {
    const activeCountry = country ?? undefined;
    return (
        <>
            <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
                <h1 className={pageHeading}>Parks</h1>
                <CountryFilter country={activeCountry} />
            </div>
            {/* A new country starts again from its first page */}
            <ParkCards key={activeCountry ?? ''} country={activeCountry} firstPage={{ items: parks, next }} />
        </>
    );
}

function CountryFilter({ country }: { country: string | undefined }) {
    const hydrated = useHydrated();
    const id = useId();
    return (
        // Submitted only before hydration; after it, choosing a country is enough
        <form action={parksIndex.url()} method="get" className="flex items-center gap-2 text-sm">
            <label htmlFor={id} className="text-muted-foreground">
                Country
            </label>
            <select
                id={id}
                name="country"
                value={country ?? ''}
                onChange={event => {
                    const selected = event.target.value;
                    router.get(parksIndex.url(), selected ? { country: selected } : {}, {
                        preserveState: true,
                    });
                }}
                className={countrySelect}
            >
                <option value="" className={countryOption}>
                    <span aria-hidden="true">🌐</span> Every country
                </option>
                {countryGroups.map(({ name: group, countries }) => {
                    const options = countries.map(({ code, name }) => (
                        <option key={code} value={code} className={countryOption}>
                            <span aria-hidden="true">{flag(code)}</span> {name}
                        </option>
                    ));
                    return group ? (
                        <optgroup key={group} label={group} className={countryGroup}>
                            {options}
                        </optgroup>
                    ) : (
                        <Fragment key={countries[0]?.code}>{options}</Fragment>
                    );
                })}
            </select>
            {!hydrated && (
                <Button type="submit" variant="outline">
                    Show
                </Button>
            )}
        </form>
    );
}

function ParkCards({ country, firstPage }: { country: string | undefined; firstPage: Page<ParkResource> }) {
    const list = useRef<HTMLUListElement>(null);
    const hydrated = useHydrated();
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage,
        fetchPage: after => fetchParksPage(after, country),
        announce: count => `${count} more ${count === 1 ? 'Park' : 'Parks'} loaded.`,
    });
    return (
        <>
            {items.length === 0 ? (
                <p className={quietNote}>{country ? `No Parks in ${countryName(country)} yet.` : 'No Parks yet.'}</p>
            ) : (
                <ul aria-label="Parks" ref={list} className="grid gap-2 sm:grid-cols-2 2xl:grid-cols-3">
                    {items.map(park => {
                        const currentStatus = park.status_history.at(-1)?.status ?? null;
                        return (
                            <li key={park.id}>
                                <Link
                                    href={parkUrl(park)}
                                    className="flex h-full gap-3 rounded-md border p-2 hover:border-primary hover:bg-muted"
                                >
                                    <Placeholder name={park.name} className="size-16 shrink-0 rounded" />
                                    <span className="min-w-0 text-sm">
                                        <span className="block font-medium leading-snug break-words text-primary">
                                            {park.name}
                                        </span>
                                        <span className="block text-muted-foreground">{countryName(park.country)}</span>
                                        {currentStatus && (
                                            <span className="mt-0.5 block text-muted-foreground">
                                                <StatusName status={currentStatus} />
                                            </span>
                                        )}
                                    </span>
                                </Link>
                            </li>
                        );
                    })}
                </ul>
            )}
            <div className="mt-6 flex items-center gap-3 text-sm">
                {/* Only once hydrated: pressed before then, it would do nothing */}
                {hydrated && hasMore && (
                    <Button
                        variant="outline"
                        onClick={() => load(list.current)}
                        // Focusable while disabled, so focus stays put while the page loads
                        disabled={loading}
                        focusableWhenDisabled
                    >
                        {loading && <LoaderIcon aria-hidden="true" className="size-3.5 animate-spin" />}
                        {failed ? 'Try again' : 'Load more'}
                    </Button>
                )}
                <p role="status" className={failed ? 'text-destructive' : 'sr-only'}>
                    {failed ? 'Parks could not be loaded.' : announcement}
                </p>
            </div>
        </>
    );
}
