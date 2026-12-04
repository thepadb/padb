// The review page's Pending Revisions: each with its record, who made it and how their Revisions have fared, and each
// field before, proposed and now, lists entry by entry; Accept and Promote for Moderators and Admins, and Reject with
// an optional reason, or Withdraw on the reviewer's own. See ADR 0012 and ADR 0013
import { Form } from '@base-ui/react/form';
import { Link } from '@tanstack/react-router';
import { cn } from 'cn';
import { useEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { AccountAlert, AccountStatus } from '@/components/account-form';
import { quietNote, sectionHeading, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { parkParam } from '@/lib/park';
import {
    appliesNothing,
    contributorStanding,
    type ReviewEntry,
    type ReviewField,
    type RevisionToReview,
    reviewFields,
} from '@/lib/review';
import { maxReasonLength, rejectRevision } from '@/lib/reject-revision';
import { acceptRevision, getPendingRevisions, promoteContributor } from '@/lib/review-queue';
import { savedOn, supersededNote } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';
import { type Page, usePages } from '@/lib/use-pages';

/**
 * Pending Revisions from `firstPage`, oldest first, with "Load more" for the rest. `username` is the reviewer's, whose
 * own Revisions they can't Accept or Reject, only Withdraw, nor promote themselves; `moderates` is whether their role
 * lets them Accept and promote at all.
 */
export function PendingRevisions({
    firstPage,
    username,
    moderates,
}: {
    firstPage: Page<RevisionToReview> | null;
    username: string | null | undefined;
    moderates: boolean;
}) {
    const hydrated = useHydrated();
    const list = useRef<HTMLUListElement>(null);
    // Contributors promoted from this page, so none of their Revisions offers Promote again
    const [promoted, setPromoted] = useState<ReadonlySet<string>>(new Set());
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
                    {items.map(revision => {
                        const author = revision.contributor.username;
                        const own = author === username;
                        return (
                            <PendingRevision
                                key={revision.id}
                                revision={revision}
                                own={own}
                                accepts={moderates && !own}
                                promotes={moderates && !own && revision.contributor.in_review && !promoted.has(author)}
                                onPromoted={() => setPromoted(before => new Set(before).add(author))}
                            />
                        );
                    })}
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

/**
 * One Pending Revision, labelled by its record; once Accepted, Rejected or Withdrawn it says so, and what it skipped, in
 * place. `own` is whether it's the reviewer's, which they Withdraw rather than Reject. `promotes` is whether to offer
 * promoting its Contributor, who is in review; once promoted it says so, and calls `onPromoted`.
 */
function PendingRevision({
    revision,
    own,
    accepts,
    promotes,
    onPromoted,
}: {
    revision: RevisionToReview;
    own: boolean;
    accepts: boolean;
    promotes: boolean;
    onPromoted: () => void;
}) {
    const hydrated = useHydrated();
    const item = useRef<HTMLLIElement>(null);
    const [busy, setBusy] = useState(false);
    const [accepted, setAccepted] = useState<string>();
    const [rejected, setRejected] = useState(false);
    const [rejecting, setRejecting] = useState(false);
    const rejectButton = useRef<HTMLButtonElement>(null);
    const [promotedNote, setPromotedNote] = useState('');
    const [failure, setFailure] = useState('');
    const { username } = revision.contributor;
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
    // Withdrawing is Rejecting one's own Revision, with no reason
    const reject = async (reason = '') => {
        setBusy(true);
        setFailure('');
        const result = await rejectRevision({ data: { id: revision.id, reason } });
        setBusy(false);
        if ('failure' in result) return setFailure(result.failure);
        setRejecting(false);
        setRejected(true);
        item.current?.focus();
    };
    const cancelRejecting = () => {
        // Rendered at once, so Reject is back to take focus
        flushSync(() => {
            setRejecting(false);
            setFailure('');
        });
        rejectButton.current?.focus();
    };
    const reviewed = accepted !== undefined || rejected;
    const promote = async () => {
        setBusy(true);
        setFailure('');
        const result = await promoteContributor({ data: username });
        setBusy(false);
        if ('failure' in result) return setFailure(result.failure);
        setPromotedNote(`${username} has passed review. Their next save goes live; these Revisions stay Pending.`);
        onPromoted();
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
                <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                    <p className="text-sm">
                        By <span className="font-medium">{username}</span> ({contributorStanding(revision.contributor)})
                    </p>
                    {/* Only once hydrated: pressed before then, it would do nothing. See ADR 0013 */}
                    {hydrated && promotes && (
                        <Button variant="outline" disabled={busy} focusableWhenDisabled onClick={promote}>
                            Promote<span className="sr-only"> {username}</span>
                        </Button>
                    )}
                </div>
                <p className={quietNote}>{savedOn(revision.created_at)}</p>
            </div>
            <div className="grid gap-4">
                {fields.map(field => (
                    <FieldChange key={field.field} field={field} />
                ))}
            </div>
            {!rejecting && <AccountAlert>{failure}</AccountAlert>}
            <AccountStatus className="font-medium">
                {rejected ? (own ? 'Withdrawn.' : 'Rejected.') : accepted}
            </AccountStatus>
            <AccountStatus>{promotedNote}</AccountStatus>
            {rejecting && (
                <RejectForm
                    username={revision.contributor.username}
                    busy={busy}
                    failure={failure}
                    reject={reject}
                    cancel={cancelRejecting}
                />
            )}
            {/* Only once hydrated: pressed before then, it would do nothing */}
            {hydrated && !reviewed && !rejecting && (
                <div className="grid justify-items-start gap-2">
                    {/* Accepting still counts for its Contributor, so it can be worth doing. See ADR 0012 and ADR 0013 */}
                    {accepts && appliesNothing(fields) && (
                        <p id={noteId} className="text-sm">
                            Every change here has been changed since, so Accepting applies nothing. It still counts
                            towards {revision.contributor.username} passing review.
                        </p>
                    )}
                    <div className="flex flex-wrap gap-2">
                        {accepts && (
                            <Button
                                disabled={busy}
                                focusableWhenDisabled
                                aria-describedby={appliesNothing(fields) ? noteId : undefined}
                                onClick={accept}
                            >
                                Accept
                            </Button>
                        )}
                        {own ? (
                            <Button variant="outline" disabled={busy} focusableWhenDisabled onClick={() => reject()}>
                                Withdraw
                            </Button>
                        ) : (
                            <Button
                                ref={rejectButton}
                                variant="outline"
                                disabled={busy}
                                focusableWhenDisabled
                                onClick={() => setRejecting(true)}
                            >
                                Reject
                            </Button>
                        )}
                    </div>
                </div>
            )}
        </li>
    );
}

/** Rejecting a Revision by `username`, in place: an optional public reason, then Reject and Cancel. Opens with the reason focused. */
function RejectForm({
    username,
    busy,
    failure,
    reject,
    cancel,
}: {
    username: string;
    busy: boolean;
    failure: string;
    reject: (reason: string) => Promise<void>;
    cancel: () => void;
}) {
    const reason = useRef<HTMLInputElement>(null);
    useEffect(() => reason.current?.focus(), []);
    return (
        <Form
            aria-label="Reject"
            noValidate
            className="grid max-w-sm gap-4"
            onFormSubmit={(values: Record<string, unknown>) => reject(String(values.reason ?? ''))}
        >
            <Field name="reason">
                <FieldLabel>Reason</FieldLabel>
                <Input ref={reason} type="text" autoComplete="off" maxLength={maxReasonLength} />
                <FieldDescription>Optional. {username} and anyone else can read it.</FieldDescription>
            </Field>
            <AccountAlert>{failure}</AccountAlert>
            <div className="flex flex-wrap gap-2">
                <Button type="submit" variant="destructive" disabled={busy} focusableWhenDisabled>
                    Reject
                </Button>
                <Button type="button" variant="outline" disabled={busy} focusableWhenDisabled onClick={cancel}>
                    Cancel
                </Button>
            </div>
        </Form>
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
