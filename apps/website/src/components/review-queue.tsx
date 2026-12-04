// The review page's Pending Revisions: each with its record, who made it and how their Revisions have fared, and each
// field before, proposed and now, lists entry by entry; Accept for Moderators and Admins. See ADR 0012 and ADR 0013
import { Link } from '@tanstack/react-router';
import { cn } from 'cn';
import { useRef, useState } from 'react';
import { AccountAlert, AccountStatus } from '@/components/account-form';
import { quietNote, sectionHeading, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { parkParam } from '@/lib/park';
import {
    appliesNothing,
    contributorStanding,
    type ReviewEntry,
    type ReviewField,
    type RevisionToReview,
    reviewFields,
} from '@/lib/review';
import { acceptRevision, getPendingRevisions } from '@/lib/review-queue';
import { savedOn, supersededNote } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';
import { type Page, usePages } from '@/lib/use-pages';

/**
 * Pending Revisions from `firstPage`, oldest first, with "Load more" for the rest. `username` is the reviewer's, whose
 * own Revisions they can't Accept; `accepts` is whether their role lets them Accept at all.
 */
export function PendingRevisions({
    firstPage,
    username,
    accepts,
}: {
    firstPage: Page<RevisionToReview> | null;
    username: string | null | undefined;
    accepts: boolean;
}) {
    const hydrated = useHydrated();
    const list = useRef<HTMLUListElement>(null);
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage,
        fetchPage: after => getPendingRevisions({ data: after }),
        announce: count => `${count} more ${count === 1 ? 'Revision' : 'Revisions'} loaded.`,
        focusable: 'li',
    });
    return (
        <>
            {items.length === 0 && !failed && <p className={quietNote}>Nothing is awaiting review.</p>}
            {items.length > 0 && (
                <ul ref={list} aria-label="Pending Revisions" className="grid gap-4">
                    {items.map(revision => (
                        <PendingRevision
                            key={revision.id}
                            revision={revision}
                            accepts={accepts && revision.contributor.username !== username}
                        />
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
                    {failed ? 'Pending Revisions could not be loaded.' : announcement}
                </p>
            </div>
        </>
    );
}

/** One Pending Revision, labelled by its record; once Accepted it says so, and what it skipped, in place. */
function PendingRevision({ revision, accepts }: { revision: RevisionToReview; accepts: boolean }) {
    const hydrated = useHydrated();
    const item = useRef<HTMLLIElement>(null);
    const [busy, setBusy] = useState(false);
    const [accepted, setAccepted] = useState<string>();
    const [failure, setFailure] = useState('');
    const headingId = `revision-${revision.id}`;
    const name = revision.record.name ?? 'A Park with no name';
    const creation = revision.current === null && revision.changes.name?.from === null;
    const fields = reviewFields(revision);
    const noteId = `revision-${revision.id}-applies-nothing`;
    const accept = async () => {
        setBusy(true);
        setFailure('');
        const result = await acceptRevision({ data: revision.id });
        setBusy(false);
        if ('failure' in result) return setFailure(result.failure);
        const superseded = supersededNote(result.superseded);
        setAccepted(superseded ? `Accepted. ${superseded}` : 'Accepted.');
        // The button goes, so focus moves to the Revision, whose status says what happened
        item.current?.focus();
    };
    return (
        // Focusable from script only, so "Load more" and Accept can move focus to it
        <li
            ref={item}
            tabIndex={-1}
            aria-labelledby={headingId}
            className="grid gap-4 rounded-lg border p-4 outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
            <div className="grid gap-1">
                <h2 id={headingId} className="text-base font-semibold">
                    {/* A creation has a page once Accepted */}
                    {revision.current || accepted !== undefined ? (
                        <Link
                            to="/parks/$park"
                            params={{ park: parkParam({ id: revision.record.id, name }) }}
                            className={cn(textLink, touchTarget)}
                        >
                            {name}
                        </Link>
                    ) : (
                        name
                    )}
                    {creation && <span className="ml-2 text-sm font-normal text-muted-foreground">New Park</span>}
                </h2>
                <p className="text-sm">
                    By <span className="font-medium">{revision.contributor.username}</span> (
                    {contributorStanding(revision.contributor)})
                </p>
                <p className={quietNote}>{savedOn(revision.created_at)}</p>
            </div>
            <div className="grid gap-4">
                {fields.map(field => (
                    <FieldChange key={field.field} field={field} />
                ))}
            </div>
            <AccountAlert>{failure}</AccountAlert>
            <AccountStatus className="font-medium">{accepted}</AccountStatus>
            {/* Only once hydrated: pressed before then, it would do nothing */}
            {hydrated && accepts && accepted === undefined && (
                <div className="grid justify-items-start gap-2">
                    {/* Accepting still counts for its Contributor, so it can be worth doing. See ADR 0012 and ADR 0013 */}
                    {appliesNothing(fields) && (
                        <p id={noteId} className="text-sm">
                            Every change here has been changed since, so Accepting applies nothing. It still counts
                            towards {revision.contributor.username} passing review.
                        </p>
                    )}
                    <Button
                        disabled={busy}
                        focusableWhenDisabled
                        aria-describedby={appliesNothing(fields) ? noteId : undefined}
                        onClick={accept}
                    >
                        Accept
                    </Button>
                </div>
            )}
        </li>
    );
}

/** One field a Revision changes: a value before, proposed and now, or a list entry by entry then as it is now. */
function FieldChange({ field }: { field: ReviewField }) {
    return (
        <section aria-label={field.field} className="grid gap-1.5">
            <h3 className={sectionHeading}>{field.field}</h3>
            {field.kind === 'value' ? (
                <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 text-sm">
                    <dt className="text-muted-foreground">Before</dt>
                    <dd>{field.before ?? 'None'}</dd>
                    <dt className="text-muted-foreground">Proposed</dt>
                    <dd className="font-medium">{field.proposed ?? 'None'}</dd>
                    <dt className="text-muted-foreground">Current</dt>
                    <dd>
                        {field.current ?? 'None yet'}
                        <ChangedSince field={field} />
                    </dd>
                </dl>
            ) : (
                <>
                    <ul className="grid gap-1 text-sm">
                        {field.entries.map((entry, index) => (
                            // biome-ignore lint/suspicious/noArrayIndexKey: never reordered, and two entries may read the same
                            <li key={index}>
                                <EntryChange entry={entry} />
                            </li>
                        ))}
                    </ul>
                    <p className="text-sm">
                        <span className="text-muted-foreground">Current: </span>
                        {field.current === null
                            ? 'None yet'
                            : field.current.length === 0
                              ? 'None'
                              : field.current.join('; ')}
                        <ChangedSince field={field} />
                    </p>
                </>
            )}
        </section>
    );
}

function ChangedSince({ field }: { field: ReviewField }) {
    if (!field.changedSince) return null;
    return <span className="ml-2 text-muted-foreground">(changed since, so it would be skipped)</span>;
}

function EntryChange({ entry }: { entry: ReviewEntry }) {
    const label = entry.at ? `${entry.change} ${entry.at.toLowerCase()}` : entry.change;
    return (
        <>
            <span className="text-muted-foreground">{label}: </span>
            {entry.change === 'Changed' ? (
                <>
                    {entry.before}
                    <span aria-hidden="true"> → </span>
                    <span className="sr-only"> to </span>
                    <span className="font-medium">{entry.proposed}</span>
                </>
            ) : (
                <span className={entry.change === 'Added' ? 'font-medium' : 'line-through'}>
                    {entry.before ?? entry.proposed}
                </span>
            )}
        </>
    );
}
