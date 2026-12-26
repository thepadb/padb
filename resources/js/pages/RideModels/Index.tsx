import { Link, usePage } from '@inertiajs/react';
import { LoaderIcon } from 'lucide-react';
import { useRef } from 'react';
import { Placeholder } from '@/components/sheet';
import { pageHeading, quietNote } from '@/components/text';
import { Button, buttonVariants } from '@/components/ui/button';
import { new_ride_model } from '@/generated/routes/ride_models';
import type { RideModelsIndexProps, SharedProps } from '@/generated/types';
import { categoryName } from '@/lib/ride';
import { fetchRideModelsPage, rideModelUrl } from '@/lib/ride-model';
import { useHydrated } from '@/lib/use-hydrated';
import { usePages } from '@/lib/use-pages';
import { canEdit } from '@/lib/viewer';

export default function RideModelsIndex({ ride_models, next }: RideModelsIndexProps) {
    const { props } = usePage<SharedProps>();
    const list = useRef<HTMLUListElement>(null);
    const hydrated = useHydrated();
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage: { items: ride_models, next },
        fetchPage: fetchRideModelsPage,
        announce: count => `${count} more ${count === 1 ? 'Ride Model' : 'Ride Models'} loaded.`,
    });
    return (
        <>
            <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
                <h1 className={pageHeading}>Ride Models</h1>
                {canEdit(props.viewer) && (
                    <Link href={new_ride_model.url()} className={buttonVariants()}>
                        New Ride Model
                    </Link>
                )}
            </div>
            {items.length === 0 ? (
                <p className={quietNote}>No Ride Models yet.</p>
            ) : (
                <ul aria-label="Ride Models" ref={list} className="grid gap-2 sm:grid-cols-2 2xl:grid-cols-3">
                    {items.map(model => (
                        <li key={model.id}>
                            <Link
                                href={rideModelUrl(model)}
                                className="flex h-full gap-3 rounded-md border p-2 hover:border-primary hover:bg-muted"
                            >
                                <Placeholder name={model.name} className="size-16 shrink-0 rounded" />
                                <span className="min-w-0 text-sm">
                                    <span className="block font-medium leading-snug break-words text-primary">
                                        {model.name}
                                    </span>
                                    <span className="block text-muted-foreground">
                                        {model.manufacturer.name}
                                        {model.category && ` · ${categoryName(model.category)}`}
                                    </span>
                                </span>
                            </Link>
                        </li>
                    ))}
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
                    {failed ? 'Ride Models could not be loaded.' : announcement}
                </p>
            </div>
        </>
    );
}
