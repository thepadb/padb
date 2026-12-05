// "Your Revisions" in settings: every save the Contributor has made, newest first, with what review made of it, and
// Withdraw for those still Pending. See ADR 0012 and ADR 0013
import type { Revision } from '@padb/api-client/internal';
import { useRef, useState } from 'react';
import { AccountAlert, AccountStatus } from '@/components/account-form';
import { ContributorLink } from '@/components/contributor-link';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { getMyRevisions } from '@/lib/my-revisions';
import { rejectRevision } from '@/lib/reject-revision';
import { revisionStateName, savedOn, supersededNote } from '@/lib/revisions';
import { type Page, usePages } from '@/lib/use-pages';
import { useHydrated } from '@/lib/use-hydrated';

/**
 * The Contributor's Revisions from `firstPage`, with "Load more" for the rest, which moves focus to the first Revision
 * it brings. `created` says a Park they've just created is awaiting review. `username` is theirs, for the note linking
 * to their profile, which is left out without one.
 */
export function YourRevisions({
    firstPage,
    created,
    username,
}: {
    firstPage: Page<Revision> | null;
    created: boolean;
    username: string | null | undefined;
}) {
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
            {/* A Pending creation's Park doesn't exist yet, so its Revisions aren't public. See ADR 0013 */}
            {username && (
                <p className={`${quietNote} mb-4`}>
                    Anyone can read these on <ContributorLink username={username}>your profile</ContributorLink>, except
                    a new Park’s until it’s accepted.
                </p>
            )}
            {items.length === 0 && !failed && <p className={quietNote}>You haven’t made any edits yet.</p>}
            {items.length > 0 && (
                <ul ref={list} aria-label="Your Revisions" className="grid max-w-xl divide-y border-y">
                    {items.map(revision => (
                        <YourRevision key={revision.id} revision={revision} />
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

/** One of the Contributor's Revisions; once Withdrawn it says so in place, and focus moves to it. */
function YourRevision({ revision }: { revision: Revision }) {
    const hydrated = useHydrated();
    const item = useRef<HTMLLIElement>(null);
    const [busy, setBusy] = useState(false);
    const [withdrawn, setWithdrawn] = useState(false);
    const [failure, setFailure] = useState('');
    const state = withdrawn ? 'rejected' : revision.state;
    const superseded = supersededNote(revision.superseded_fields);
    // Withdrawing is Rejecting their own Revision, as the API's reject does
    const withdraw = async () => {
        setBusy(true);
        setFailure('');
        const result = await rejectRevision({ data: { id: revision.id } });
        setBusy(false);
        if ('failure' in result) return setFailure(result.failure);
        setWithdrawn(true);
        // The button goes, so focus moves to the Revision, whose status says what happened
        item.current?.focus();
    };
    return (
        // Focusable from script only, so "Load more" and Withdraw can move focus to it
        <li
            ref={item}
            tabIndex={-1}
            className="grid gap-1 py-3 outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
            <div className="flex flex-wrap items-baseline justify-between gap-x-4">
                <p className="font-medium">{revision.record.name ?? 'A removed Park'}</p>
                <p className="text-sm">{revisionStateName(state)}</p>
            </div>
            <p className={quietNote}>{savedOn(revision.created_at)}</p>
            {revision.rejected_reason && <p className="text-sm">Reason: {revision.rejected_reason}</p>}
            {superseded && <p className={quietNote}>{superseded}</p>}
            <AccountStatus>{withdrawn && 'Withdrawn.'}</AccountStatus>
            <AccountAlert>{failure}</AccountAlert>
            {/* Only once hydrated: pressed before then, it would do nothing */}
            {hydrated && state === 'pending' && (
                <div className="mt-1">
                    <Button variant="outline" disabled={busy} focusableWhenDisabled onClick={withdraw}>
                        Withdraw
                    </Button>
                </div>
            )}
        </li>
    );
}
