import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { AccountAlert } from '@/components/account-form';
import { ContributorLink } from '@/components/contributor-link';
import { RevisionActionForm } from '@/components/revision-action-form';
import { EmptyNote } from '@/components/sheet';
import { quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { withdraw } from '@/generated/routes/review';
import type { RevisionPage, RevisionResource } from '@/generated/types';
import { recordReviews, skippedFieldNames } from '@/lib/review';
import { dayOf, savedOn } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';
import { usePages } from '@/lib/use-pages';

export function RevisionList({
    page,
    endpoint,
    leading,
}: {
    page: RevisionPage;
    endpoint: (after?: string) => string;
    leading: 'author' | 'record' | 'mine';
}) {
    const hydrated = useHydrated();
    const list = useRef<HTMLOListElement>(null);
    const mine = leading === 'mine';
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage: { items: page.revisions, next: page.next },
        async fetchPage(after) {
            const response = await fetch(endpoint(after), { headers: { Accept: 'application/json' } });
            if (!response.ok) return null;
            const more: RevisionPage = await response.json();
            return { items: more.revisions, next: more.next };
        },
        announce: count => `${count} more ${count === 1 ? 'Revision' : 'Revisions'} loaded.`,
        focusable: 'li',
        focusOnAppend: mine,
    });
    if (items.length === 0)
        return <EmptyNote>{mine ? 'You haven’t made any edits yet.' : 'No Revisions yet.'}</EmptyNote>;
    return (
        <>
            <ol ref={list} aria-label={mine ? 'Your Revisions' : 'Revisions'} className="divide-y text-sm">
                {items.map(revision => {
                    if (revision.erased_at) {
                        return <ErasedRevisionItem key={revision.id} revision={revision} at={revision.erased_at} />;
                    }
                    return leading === 'mine' ? (
                        <OwnRevisionItem key={revision.id} revision={revision} hydrated={hydrated} />
                    ) : (
                        <RevisionItem key={revision.id} revision={revision} leading={leading} />
                    );
                })}
            </ol>
            {hydrated && hasMore && (
                <Button variant="outline" disabled={loading} focusableWhenDisabled onClick={() => load(list.current)}>
                    {failed ? 'Try again' : 'Load more'}
                </Button>
            )}
            <p role="status" className={failed ? 'text-sm text-destructive' : 'sr-only'}>
                {failed ? `${mine ? 'Your' : 'The'} Revisions could not be loaded.` : announcement}
            </p>
        </>
    );
}

const stateNames = { pending: 'Awaiting review', accepted: 'Accepted', rejected: 'Rejected' };

function ErasedRevisionItem({ revision, at }: { revision: RevisionResource; at: string }) {
    return (
        <li tabIndex={-1} className="py-2 outline-none focus-visible:ring-2 focus-visible:ring-ring">
            <p className="font-medium break-words">
                Deleted
                {revision.erased_by && (
                    <>
                        {' by '}
                        <ContributorLink username={revision.erased_by} className={touchTarget} />
                    </>
                )}
            </p>
            <p className={quietNote}>
                <time dateTime={at}>{dayOf(at)}</time>
            </p>
            {revision.rejected_reason && <p>{revision.rejected_reason}</p>}
        </li>
    );
}

function OwnRevisionItem({ revision, hydrated }: { revision: RevisionResource; hydrated: boolean }) {
    const item = useRef<HTMLLIElement>(null);
    const [withdrawn, setWithdrawn] = useState(revision.withdrawn);
    const state = withdrawn ? 'rejected' : revision.state;
    const record = recordReviews[revision.record.type];
    return (
        <li
            ref={item}
            tabIndex={-1}
            className="grid gap-1 py-3 outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
            <div className="flex flex-wrap items-baseline justify-between gap-x-4">
                <p className="font-medium">{revision.record.name ?? `A removed ${record.label}`}</p>
                <p>{stateNames[state as keyof typeof stateNames]}</p>
            </div>
            <p className={quietNote}>
                {record.label}
                {revision.created_at && ` · ${savedOn(revision.created_at)}`}
            </p>
            {revision.rejected_reason && <p>Reason: {revision.rejected_reason}</p>}
            {revision.superseded_fields.length > 0 && (
                <p className={quietNote}>
                    Not applied, as it changed since:{' '}
                    {skippedFieldNames(revision.record.type, revision.superseded_fields)}.
                </p>
            )}
            <p role="status">{withdrawn ? 'Withdrawn.' : ''}</p>
            {hydrated && state === 'pending' && (
                <RevisionActionForm
                    action={withdraw.url({ revision: revision.id })}
                    className="mt-1"
                    preserveState
                    onDone={() => {
                        flushSync(() => setWithdrawn(true));
                        item.current?.focus();
                    }}
                >
                    {({ errors, processing }) => (
                        <>
                            {errors.revision && <AccountAlert>{errors.revision}</AccountAlert>}
                            <Button type="submit" variant="outline" disabled={processing} focusableWhenDisabled>
                                Withdraw
                            </Button>
                        </>
                    )}
                </RevisionActionForm>
            )}
        </li>
    );
}

function RevisionItem({ revision, leading }: { revision: RevisionResource; leading: 'author' | 'record' }) {
    const { record } = revision;
    const recordReview = recordReviews[record.type];
    return (
        <li tabIndex={-1} className="py-2 outline-none focus-visible:ring-2 focus-visible:ring-ring">
            <p className="font-medium break-words">
                {leading === 'author' ? (
                    revision.author && <ContributorLink username={revision.author} className={touchTarget} />
                ) : (
                    <Link href={recordReview.recordUrl(record)} className={cn(textLink, touchTarget)}>
                        {record.name ?? recordReview.label}
                    </Link>
                )}
            </p>
            <p className={quietNote}>
                {revision.created_at && (
                    <>
                        <time dateTime={revision.created_at}>{savedOn(revision.created_at)}</time>
                        {' · '}
                    </>
                )}
                <span className="capitalize">{revision.state}</span>
            </p>
            {revision.rejected_reason && <p>{revision.rejected_reason}</p>}
        </li>
    );
}
