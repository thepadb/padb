import { Link, usePage } from '@inertiajs/react';
import { LoaderIcon } from 'lucide-react';
import { useRef } from 'react';
import { Placeholder } from '@/components/sheet';
import { pageHeading, quietNote } from '@/components/text';
import { Button, buttonVariants } from '@/components/ui/button';
import { new_operator } from '@/generated/routes/operators';
import type { OperatorsIndexProps, SharedProps } from '@/generated/types';
import { countryName } from '@/lib/country';
import { fetchOperatorsPage, operatorUrl } from '@/lib/operator';
import { useHydrated } from '@/lib/use-hydrated';
import { usePages } from '@/lib/use-pages';
import { canEdit } from '@/lib/viewer';

export default function OperatorsIndex({ operators, next }: OperatorsIndexProps) {
    const { props } = usePage<SharedProps>();
    const list = useRef<HTMLUListElement>(null);
    const hydrated = useHydrated();
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage: { items: operators, next },
        fetchPage: fetchOperatorsPage,
        announce: count => `${count} more ${count === 1 ? 'Operator' : 'Operators'} loaded.`,
    });
    return (
        <>
            <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
                <h1 className={pageHeading}>Operators</h1>
                {canEdit(props.viewer) && (
                    <Link href={new_operator.url()} className={buttonVariants()}>
                        New Operator
                    </Link>
                )}
            </div>
            {items.length === 0 ? (
                <p className={quietNote}>No Operators yet.</p>
            ) : (
                <ul aria-label="Operators" ref={list} className="grid gap-2 sm:grid-cols-2 2xl:grid-cols-3">
                    {items.map(operator => (
                        <li key={operator.id}>
                            <Link
                                href={operatorUrl(operator)}
                                className="flex h-full gap-3 rounded-md border p-2 hover:border-primary hover:bg-muted"
                            >
                                <Placeholder name={operator.name} className="size-16 shrink-0 rounded" />
                                <span className="min-w-0 text-sm">
                                    <span className="block font-medium leading-snug break-words text-primary">
                                        {operator.name}
                                    </span>
                                    {operator.country && (
                                        <span className="block text-muted-foreground">
                                            {countryName(operator.country)}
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
                    {failed ? 'Operators could not be loaded.' : announcement}
                </p>
            </div>
        </>
    );
}
