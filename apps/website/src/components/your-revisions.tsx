// "Your Revisions" in settings: every save the Contributor has made, newest first, with what review made of it. See
// ADR 0012 and ADR 0013
import type { MyRevision } from '@padb/api-client/internal';
import { useRef } from 'react';
import { AccountStatus } from '@/components/account-form';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { getMyRevisions } from '@/lib/my-revisions';
import { revisionStateName, savedOn, supersededNote } from '@/lib/revisions';
import { type Page, usePages } from '@/lib/use-pages';
import { useHydrated } from '@/lib/use-hydrated';

/**
 * The Contributor's Revisions from `firstPage`, with "Load more" for the rest, which moves focus to the first Revision
 * it brings. `created` says a Park they've just created is awaiting review.
 */
export function YourRevisions({ firstPage, created }: { firstPage: Page<MyRevision> | null; created: boolean }) {
    const hydrated = useHydrated();
    const list = useRef<HTMLUListElement>(null);
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage,
        fetchPage: after => getMyRevisions({ data: after }),
        announce: count => `${count} more ${count === 1 ? 'Revision' : 'Revisions'} loaded.`,
        focusable: 'li',
    });
    return (
        <>
            <AccountStatus className="mb-4">
                {created && 'Your new Park is awaiting review. It appears on PADB once it’s accepted.'}
            </AccountStatus>
            {items.length === 0 && !failed && <p className={quietNote}>You haven’t made any edits yet.</p>}
            {items.length > 0 && (
                <ul ref={list} aria-label="Your Revisions" className="grid max-w-xl divide-y border-y">
                    {items.map(revision => (
                        // Focusable from script only, so "Load more" can move focus to what it brought
                        <li
                            key={revision.id}
                            tabIndex={-1}
                            className="grid gap-1 py-3 outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        >
                            <RevisionSummary revision={revision} />
                        </li>
                    ))}
                </ul>
            )}
            <div className="mt-4 flex items-center gap-3 text-sm">
                {/* Only once hydrated: pressed before then, it would do nothing */}
                {hydrated && hasMore && (
                    <Button
                        variant="outline"
                        disabled={loading}
                        focusableWhenDisabled
                        onClick={() => load(list.current)}
                    >
                        {failed ? 'Try again' : 'Load more'}
                    </Button>
                )}
                <p role="status" className={failed ? 'text-destructive' : 'sr-only'}>
                    {failed ? 'Your Revisions could not be loaded.' : announcement}
                </p>
            </div>
        </>
    );
}

function RevisionSummary({ revision }: { revision: MyRevision }) {
    const superseded = supersededNote(revision.superseded_fields);
    return (
        <>
            <div className="flex flex-wrap items-baseline justify-between gap-x-4">
                <p className="font-medium">{revision.record.name ?? 'A removed Park'}</p>
                <p className="text-sm">{revisionStateName(revision.state)}</p>
            </div>
            <p className={quietNote}>{savedOn(revision.created_at)}</p>
            {revision.rejected_reason && <p className="text-sm">Reason: {revision.rejected_reason}</p>}
            {superseded && <p className={quietNote}>{superseded}</p>}
        </>
    );
}
