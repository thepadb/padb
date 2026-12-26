import { Link, usePage } from '@inertiajs/react';
import { LoaderIcon } from 'lucide-react';
import { useRef } from 'react';
import { Placeholder } from '@/components/sheet';
import { pageHeading, quietNote } from '@/components/text';
import { Button, buttonVariants } from '@/components/ui/button';
import { new_manufacturer } from '@/generated/routes/manufacturers';
import type { ManufacturersIndexProps, SharedProps } from '@/generated/types';
import { countryName } from '@/lib/country';
import { fetchManufacturersPage, manufacturerUrl } from '@/lib/manufacturer';
import { useHydrated } from '@/lib/use-hydrated';
import { usePages } from '@/lib/use-pages';
import { canEdit } from '@/lib/viewer';

export default function ManufacturersIndex({ manufacturers, next }: ManufacturersIndexProps) {
    const { props } = usePage<SharedProps>();
    const list = useRef<HTMLUListElement>(null);
    const hydrated = useHydrated();
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage: { items: manufacturers, next },
        fetchPage: fetchManufacturersPage,
        announce: count => `${count} more ${count === 1 ? 'Manufacturer' : 'Manufacturers'} loaded.`,
    });
    return (
        <>
            <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
                <h1 className={pageHeading}>Manufacturers</h1>
                {canEdit(props.viewer) && (
                    <Link href={new_manufacturer.url()} className={buttonVariants()}>
                        New Manufacturer
                    </Link>
                )}
            </div>
            {items.length === 0 ? (
                <p className={quietNote}>No Manufacturers yet.</p>
            ) : (
                <ul aria-label="Manufacturers" ref={list} className="grid gap-2 sm:grid-cols-2 2xl:grid-cols-3">
                    {items.map(manufacturer => (
                        <li key={manufacturer.id}>
                            <Link
                                href={manufacturerUrl(manufacturer)}
                                className="flex h-full gap-3 rounded-md border p-2 hover:border-primary hover:bg-muted"
                            >
                                <Placeholder name={manufacturer.name} className="size-16 shrink-0 rounded" />
                                <span className="min-w-0 text-sm">
                                    <span className="block font-medium leading-snug break-words text-primary">
                                        {manufacturer.name}
                                    </span>
                                    {manufacturer.country && (
                                        <span className="block text-muted-foreground">
                                            {countryName(manufacturer.country)}
                                        </span>
                                    )}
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
                    {failed ? 'Manufacturers could not be loaded.' : announcement}
                </p>
            </div>
        </>
    );
}
