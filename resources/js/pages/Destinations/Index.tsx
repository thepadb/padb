import { Link } from '@inertiajs/react';
import { LoaderIcon } from 'lucide-react';
import { useRef } from 'react';
import { Placeholder, StatusName } from '@/components/sheet';
import { pageHeading, quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { destinations as listDestinations } from '@/generated/routes/web_reads';
import type { DestinationsIndexProps } from '@/generated/types';
import { countryName } from '@/lib/country';
import { parkUrl } from '@/lib/park';
import { resortUrl } from '@/lib/resort';
import { useHydrated } from '@/lib/use-hydrated';
import { usePages } from '@/lib/use-pages';

export default function DestinationsIndex({ destinations, next }: DestinationsIndexProps) {
    const list = useRef<HTMLUListElement>(null);
    const hydrated = useHydrated();
    const { items, hasMore, failed, loading, announcement, load } = usePages({
        firstPage: { items: destinations, next },
        fetchPage: async after => {
            const response = await fetch(listDestinations.url({ query: { after } }));
            if (!response.ok) return null;
            const page = (await response.json()) as DestinationsIndexProps;
            return { items: page.destinations, next: page.next };
        },
        announce: count => `${count} more ${count === 1 ? 'Destination' : 'Destinations'} loaded.`,
    });
    return (
        <>
            <h1 className={pageHeading}>Destinations</h1>
            {items.length === 0 ? (
                <p className={quietNote}>No Destinations yet.</p>
            ) : (
                <ul aria-label="Destinations" ref={list} className="mt-6 grid gap-2 sm:grid-cols-2 2xl:grid-cols-3">
                    {items.map(destination => {
                        const currentStatus = destination.status_history.at(-1)?.status;
                        return (
                            <li key={destination.id}>
                                <Link
                                    href={destination.type === 'resort' ? resortUrl(destination) : parkUrl(destination)}
                                    className="flex h-full gap-3 rounded-md border p-2 hover:border-primary hover:bg-muted"
                                >
                                    <Placeholder name={destination.name} className="size-16 shrink-0 rounded" />
                                    <span className="min-w-0 text-sm">
                                        <span className="block font-medium leading-snug break-words text-primary">
                                            {destination.name}
                                        </span>
                                        <span className="block text-muted-foreground">
                                            {destination.type === 'resort' ? 'Resort' : 'Park'} ·{' '}
                                            {countryName(destination.country)}
                                        </span>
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
                {hydrated && hasMore && (
                    <Button
                        variant="outline"
                        onClick={() => load(list.current)}
                        disabled={loading}
                        focusableWhenDisabled
                    >
                        {loading && <LoaderIcon aria-hidden="true" className="size-3.5 animate-spin" />}
                        {failed ? 'Try again' : 'Load more'}
                    </Button>
                )}
                <p role="status" className={failed ? 'text-destructive' : 'sr-only'}>
                    {failed ? 'Destinations could not be loaded.' : announcement}
                </p>
            </div>
        </>
    );
}
