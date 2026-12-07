// The review page's lists: Pending Revisions and recent Accepted and Rejected ones, each with its record, who made it
// and how their Revisions have fared, and each field before, proposed or after, and now, lists entry by entry. Pending
// ones have Accept and Promote for Moderators and Admins, and Reject with an optional reason, or Withdraw on the
// reviewer's own; Accepted ones have Reject, and Demote beside it for Moderators and Admins; Rejected ones are read
// only, saying who Rejected each, when and why. See ADR 0003, ADR 0012 and ADR 0013
import { Form } from '@base-ui/react/form';
import { Link } from '@tanstack/react-router';
import { cn } from 'cn';
import { type ReactNode, useEffect, useId, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { AccountAlert, AccountStatus } from '@/components/account-form';
import { ContributorLink } from '@/components/contributor-link';
import { quietNote, sectionHeading, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { demoteContributor, promoteContributor } from '@/lib/moderation';
import { parkParam } from '@/lib/park';
import { maxReasonLength, rejectRevision } from '@/lib/reject-revision';
import {
    appliesNothing,
    contributorStanding,
    type ReviewEntry,
    type ReviewField,
    type RevisionToReview,
    reviewFields,
} from '@/lib/review';
import { acceptRevision, getAcceptedRevisions, getPendingRevisions, getRejectedRevisions } from '@/lib/review-queue';
import { acceptedOn, keptNote, onDay, savedOn, supersededNote } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';
import { type Page, usePages } from '@/lib/use-pages';

/**
 * Whether each Contributor promoted or Demoted from this page is now in review, by username, so every
 * Revision of theirs, on either tab, offers what fits. Contributors not in it are as the API listed them.
 */
export type ReviewStandings = {
    inReview: ReadonlyMap<string, boolean>;
    set: (username: string, inReview: boolean) => void;
};

/** The review page's lists, as each is named and worded. */
const lists = {
    pending: {
        label: 'Pending Revisions',
        empty: 'Nothing is awaiting review.',
        failed: 'Pending Revisions could not be loaded.',
        fetchPage: (after: string | undefined) => getPendingRevisions({ data: after }),
    },
    accepted: {
        label: 'Recent Revisions',
        empty: 'Nothing has been Accepted yet.',
        failed: 'Recent Revisions could not be loaded.',
        fetchPage: (after: string | undefined) => getAcceptedRevisions({ data: after }),
    },
    rejected: {
        label: 'Rejected Revisions',
        empty: 'Nothing has been Rejected yet.',
        failed: 'Rejected Revisions could not be loaded.',
        fetchPage: (after: string | undefined) => getRejectedRevisions({ data: after }),
    },
} as const;

/** What the reviewer may do, shared by the lists that offer anything. */
type Reviewer = {
    /** The reviewer's username, whose own Revisions they can't Accept, nor promote or Demote themselves */
    username: string | null | undefined;
    /** Whether their role lets them Accept, promote and Demote at all */
    moderates: boolean;
    standings: ReviewStandings;
};

/**
 * Pending Revisions from `firstPage`, oldest first, with "Load more" for the rest. `onAccepted` runs on each Accept, so
 * the Recent list can be brought up to date, and `onRejected` on each Reject, so the Rejected list can.
 */
export function PendingRevisions({
    firstPage,
    onAccepted,
    onRejected,
    ...reviewer
}: Reviewer & { firstPage: Page<RevisionToReview> | null; onAccepted: () => void; onRejected: () => void }) {
    return (
        <RevisionList
            list="pending"
            firstPage={firstPage}
            reviewer={reviewer}
            onAccepted={onAccepted}
            onRejected={onRejected}
        />
    );
}

/**
 * Recent Accepted Revisions from `firstPage`, most recently Accepted first, with "Load more" for the rest. `onRejected`
 * runs on each Reject, so the Rejected list can be brought up to date.
 */
export function RecentRevisions({
    firstPage,
    onRejected,
    ...reviewer
}: Reviewer & { firstPage: Page<RevisionToReview> | null; onRejected: () => void }) {
    return <RevisionList list="accepted" firstPage={firstPage} reviewer={reviewer} onRejected={onRejected} />;
}

/**
 * Recent Rejected Revisions from `firstPage`, less Withdrawals and those Rejected with a Removal, most recently
 * Rejected first, with "Load more" for the rest. Read only: nothing here changes a Revision.
 */
export function RejectedRevisions({ firstPage }: { firstPage: Page<RevisionToReview> | null }) {
    return <RevisionList list="rejected" firstPage={firstPage} />;
}

function RevisionList({
    list,
    firstPage,
    reviewer,
    onAccepted,
    onRejected,
}: {
    list: keyof typeof lists;
    firstPage: Page<RevisionToReview> | null;
    /** Left out for the Rejected list, which offers nothing to do */
    reviewer?: Reviewer;
    onAccepted?: () => void;
    onRejected?: () => void;
}) {
    const hydrated = useHydrated();
    const element = useRef<HTMLUListElement>(null);
    const { label, empty, failed: failedNote, fetchPage } = lists[list];
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage,
        fetchPage,
        announce: count => `${count} more ${count === 1 ? 'Revision' : 'Revisions'} loaded.`,
        focusable: 'li',
    });
    return (
        <>
            {items.length === 0 && !failed && <p className={quietNote}>{empty}</p>}
            {items.length > 0 && (
                <ul ref={element} aria-label={label} className="grid gap-4">
                    {items.map(revision => {
                        if (list === 'rejected' || !reviewer) {
                            return <RejectedRevisionItem key={revision.id} revision={revision} />;
                        }
                        const { username, moderates, standings } = reviewer;
                        const author = revision.contributor.username;
                        const own = author === username;
                        const inReview = standings.inReview.get(author) ?? revision.contributor.in_review;
                        const pending = revision.state === 'pending';
                        return (
                            <RevisionToReviewItem
                                key={revision.id}
                                revision={revision}
                                own={own}
                                accepts={pending && moderates && !own}
                                removes={moderates}
                                promotes={pending && moderates && !own && inReview}
                                demotes={!pending && moderates && !own && !inReview && revision.contributor.has_account}
                                onAccepted={onAccepted}
                                onRejected={onRejected}
                                onStanding={inReview => standings.set(author, inReview)}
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
                        onClick={() => load(element.current)}
                    >
                        {failed ? 'Try again' : 'Load more'}
                    </Button>
                )}
                <p role="status" className={failed ? 'text-destructive' : 'sr-only'}>
                    {failed ? failedNote : announcement}
                </p>
            </div>
        </>
    );
}

/**
 * One Revision to review, labelled by its record; once Accepted, Rejected or Withdrawn it says so, and what it skipped
 * or left, in place. `own` is whether it's the reviewer's, which they Withdraw rather than Reject while Pending. Any
 * whose record hasn't gone can be Rejected; an Accepted creation's removes it, so only when `removes`, for Moderators
 * and Admins. One whose record has gone can't be Accepted either. `promotes` and `demotes` are whether to offer
 * promoting its Contributor, who is in review, or Demoting them; once done it says so, and calls `onStanding`.
 */
function RevisionToReviewItem({
    revision,
    own,
    accepts: mayAccept,
    removes: mayRemove,
    promotes,
    demotes,
    onAccepted,
    onRejected,
    onStanding,
}: {
    revision: RevisionToReview;
    own: boolean;
    accepts: boolean;
    removes: boolean;
    promotes: boolean;
    demotes: boolean;
    onAccepted?: () => void;
    onRejected?: () => void;
    onStanding: (inReview: boolean) => void;
}) {
    const hydrated = useHydrated();
    const item = useRef<HTMLLIElement>(null);
    const [busy, setBusy] = useState(false);
    const [accepted, setAccepted] = useState<string>();
    const [rejected, setRejected] = useState<string>();
    const [rejectedReason, setRejectedReason] = useState('');
    const [rejecting, setRejecting] = useState(false);
    const rejectButton = useRef<HTMLButtonElement>(null);
    const [standingNote, setStandingNote] = useState('');
    const [failure, setFailure] = useState('');
    const { username } = revision.contributor;
    const headingId = `revision-${revision.id}`;
    const pending = revision.state === 'pending';
    const creation = revision.changes.name?.from === null;
    // A record removed since, by Rejecting its creation, has nothing to apply to or set back. See ADR 0012
    const gone = !creation && revision.current === null;
    const name = revision.record.name ?? (gone ? 'A removed Park' : 'A Park with no name');
    const accepts = mayAccept && !gone;
    const fields = reviewFields(revision);
    const noteId = `revision-${revision.id}-applies-nothing`;
    const nothing = appliesNothing(fields);
    // Rejecting an Accepted creation removes its record, which only Moderators and Admins may. See GLOSSARY.md
    const removes = creation && !pending;
    const rejects = pending || (!gone && (!removes || mayRemove));
    const withdraws = own && pending;
    const accept = async () => {
        setBusy(true);
        setFailure('');
        const result = await acceptRevision({ data: revision.id });
        setBusy(false);
        if ('failure' in result) return setFailure(result.failure);
        const superseded = supersededNote(result.superseded);
        setAccepted(superseded ? `Accepted. ${superseded}` : 'Accepted.');
        onAccepted?.();
        // The button goes, so focus moves to the Revision, whose status says what happened
        item.current?.focus();
    };
    // Withdrawing is Rejecting one's own Pending Revision, with no reason
    const reject = async (reason = '') => {
        setBusy(true);
        setFailure('');
        const result = await rejectRevision({ data: { id: revision.id, reason } }).catch(() => ({
            failure: 'Something went wrong. Try again.',
        }));
        setBusy(false);
        if ('failure' in result) return setFailure(result.failure);
        setRejecting(false);
        const kept = keptNote(result.kept);
        let done = withdraws ? 'Withdrawn.' : 'Rejected.';
        if (removes) done = `Rejected. ${name} is removed.`;
        setRejected(kept ? `${done} ${kept}` : done);
        // As the API keeps it, so the reviewer sees what the Contributor will
        setRejectedReason(reason.trim());
        onRejected?.();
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
    const reviewed = accepted !== undefined || rejected !== undefined;
    // A creation has a page once Accepted, until Rejecting it removes it
    const linked = (revision.current !== null && !(removes && rejected !== undefined)) || accepted !== undefined;
    // Whether Accept, Reject or Withdraw are still to offer
    const decides = !reviewed && (accepts || rejects);
    const changeStanding = async (inReview: boolean) => {
        setBusy(true);
        setFailure('');
        const result = inReview
            ? await demoteContributor({ data: username })
            : await promoteContributor({ data: username });
        setBusy(false);
        if ('failure' in result) return setFailure(result.failure);
        setStandingNote(
            inReview
                ? `${username} is Demoted. Their next save will be Pending.`
                : `${username} has passed review. Their next save goes live; these Revisions stay Pending.`,
        );
        onStanding(inReview);
        // The button goes, so focus moves to the Revision, whose status says what happened
        item.current?.focus();
    };
    return (
        // Focusable from script only, so "Load more", Accept and Reject can move focus to it
        <li
            ref={item}
            tabIndex={-1}
            aria-labelledby={headingId}
            className="grid gap-4 rounded-lg border p-4 outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
            <RevisionHeader revision={revision} headingId={headingId} name={name} linked={linked} creation={creation}>
                {/* Only once hydrated: pressed before then, it would do nothing. See ADR 0013 */}
                {hydrated && promotes && (
                    <Button
                        variant="outline"
                        disabled={busy}
                        focusableWhenDisabled
                        onClick={() => changeStanding(false)}
                    >
                        Promote
                        <span className="sr-only"> {username}</span>
                    </Button>
                )}
            </RevisionHeader>
            <div className="grid gap-4">
                {fields.map(field => (
                    <FieldChange key={field.field} field={field} wording={fieldWording(revision)} />
                ))}
            </div>
            {!rejecting && <AccountAlert>{failure}</AccountAlert>}
            <AccountStatus className="font-medium">
                {rejected ?? accepted}
                {/* In the status, so it's announced with it */}
                {rejectedReason && <span className="block font-normal"> Reason: {rejectedReason}</span>}
            </AccountStatus>
            <AccountStatus>{standingNote}</AccountStatus>
            {rejecting && (
                <RejectForm
                    username={username}
                    removedName={removes ? name : undefined}
                    busy={busy}
                    failure={failure}
                    reject={reject}
                    cancel={cancelRejecting}
                />
            )}
            {/* Only once hydrated: pressed before then, it would do nothing. Demote stays once Rejected, as a bad edit
                is often why */}
            {hydrated && !rejecting && (decides || demotes) && (
                <div className="grid justify-items-start gap-2">
                    {/* Accepting still counts for its Contributor, and Rejecting against them, so either can be worth
                        doing. See ADR 0012 and ADR 0013 */}
                    {decides && nothing && (pending ? accepts : rejects) && (
                        <p id={noteId} className="text-sm">
                            {pending
                                ? `Every change here has been changed since, so Accepting applies nothing. It still counts towards ${username} passing review.`
                                : `Every change here has been changed since, so Rejecting sets nothing back. It still counts against ${username}.`}
                        </p>
                    )}
                    <div className="flex flex-wrap gap-2">
                        {decides && accepts && (
                            <Button
                                disabled={busy}
                                focusableWhenDisabled
                                aria-describedby={nothing ? noteId : undefined}
                                onClick={accept}
                            >
                                Accept
                            </Button>
                        )}
                        {decides && withdraws && (
                            <Button variant="outline" disabled={busy} focusableWhenDisabled onClick={() => reject()}>
                                Withdraw
                            </Button>
                        )}
                        {decides && !withdraws && rejects && (
                            <Button
                                ref={rejectButton}
                                variant="outline"
                                disabled={busy}
                                focusableWhenDisabled
                                aria-describedby={nothing && !pending ? noteId : undefined}
                                onClick={() => setRejecting(true)}
                            >
                                Reject
                            </Button>
                        )}
                        {demotes && (
                            <Button
                                variant="outline"
                                disabled={busy}
                                focusableWhenDisabled
                                onClick={() => changeStanding(true)}
                            >
                                Demote
                                <span className="sr-only"> {username}</span>
                            </Button>
                        )}
                    </div>
                </div>
            )}
        </li>
    );
}

/**
 * One Rejected Revision, labelled by its record, read only: who Rejected it and when, whether it had been Accepted
 * first, any reason, and any fields left as they were. One erased by an Admin Delete is marked "Deleted", shows no
 * changes, and gives the Delete's public reason. See ADR 0003 and ADR 0012
 */
function RejectedRevisionItem({ revision }: { revision: RevisionToReview }) {
    const headingId = `revision-${revision.id}`;
    const erased = revision.erased_at !== null;
    const creation = revision.changes.name?.from === null;
    const name =
        revision.record.name
        ?? (erased ? 'A deleted Park' : revision.current === null ? 'A removed Park' : 'A Park with no name');
    const fields = erased ? [] : reviewFields(revision);
    // An Admin Delete leaves `kept_fields`, but what they name is gone with the rest
    const kept = erased ? '' : keptNote(revision.kept_fields);
    return (
        // Focusable from script only, so "Load more" can move focus to it
        <li
            tabIndex={-1}
            aria-labelledby={headingId}
            className="grid gap-4 rounded-lg border p-4 outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
            <RevisionHeader
                revision={revision}
                headingId={headingId}
                name={name}
                linked={revision.current !== null}
                creation={creation}
                deleted={erased}
            />
            <div className="grid gap-1 text-sm">
                <p className="font-medium">
                    {revision.rejected_by && revision.rejected_at ? (
                        <>
                            Rejected by <ContributorLink username={revision.rejected_by} />{' '}
                            {onDay(revision.rejected_at)}
                        </>
                    ) : (
                        'Rejected'
                    )}
                </p>
                {revision.accepted_at && <p>Accepted, later Rejected</p>}
                {kept && <p>{kept}</p>}
                {revision.rejected_reason && <p>Reason: {revision.rejected_reason}</p>}
            </div>
            {fields.length > 0 && (
                <div className="grid gap-4">
                    {fields.map(field => (
                        <FieldChange key={field.field} field={field} wording={fieldWording(revision)} />
                    ))}
                </div>
            )}
        </li>
    );
}

/** How a mark beside a record's name, "New Park" or "Deleted", is set. */
const nameMark = 'ml-2 text-sm font-normal text-muted-foreground';

/**
 * The top of a Revision's block: its `h2`, `headingId`, the record's `name`, linked to its sheet when `linked`, marked
 * "New Park" for a `creation` and "Deleted" when `deleted`; then "By" its Contributor with their counts, and any
 * `children` beside it; then the days it was saved and Accepted.
 */
function RevisionHeader({
    revision,
    headingId,
    name,
    linked,
    creation,
    deleted = false,
    children,
}: {
    revision: RevisionToReview;
    headingId: string;
    name: string;
    linked: boolean;
    creation: boolean;
    deleted?: boolean;
    children?: ReactNode;
}) {
    return (
        <div className="grid gap-1">
            <h2 id={headingId} className="text-base font-semibold">
                {linked ? (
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
                {creation && <span className={nameMark}>New Park</span>}
                {deleted && <span className={nameMark}>Deleted</span>}
            </h2>
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                <p className="text-sm">
                    By <ContributorLink username={revision.contributor.username} className="font-medium" /> (
                    {contributorStanding(revision.contributor)})
                </p>
                {children}
            </div>
            <p className={quietNote}>
                {savedOn(revision.created_at)}
                {revision.accepted_at && `, ${acceptedOn(revision.accepted_at)}`}
            </p>
        </div>
    );
}

/** How fields are worded, by where a Revision is in review. */
const fieldWordings = {
    pending: { after: 'Proposed', changedSince: '(changed since, so it would be skipped)' },
    accepted: { after: 'After', changedSince: '(changed since, so Rejecting leaves it)' },
    rejectedOnceAccepted: { after: 'After', changedSince: '(changed since, so Rejecting left it)' },
    rejectedPending: { after: 'Proposed', changedSince: '(changed since)' },
} as const satisfies Record<string, FieldWording>;

/** How `revision`'s fields are worded: Proposed until Accepted, After once, and what being changed since meant. */
function fieldWording({ state, accepted_at }: RevisionToReview): FieldWording {
    if (state !== 'rejected') return fieldWordings[state];
    return accepted_at ? fieldWordings.rejectedOnceAccepted : fieldWordings.rejectedPending;
}

/**
 * Rejecting a Revision by `username`, in place: an optional public reason, then Reject and Cancel. Opens with the reason
 * focused. `removedName` is the record's name when it's an Accepted creation, so Rejecting it removes the record.
 */
function RejectForm({
    username,
    removedName,
    busy,
    failure,
    reject,
    cancel,
}: {
    username: string;
    removedName?: string;
    busy: boolean;
    failure: string;
    reject: (reason: string) => Promise<void>;
    cancel: () => void;
}) {
    const reason = useRef<HTMLInputElement>(null);
    const warningId = useId();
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
            {removedName && (
                <p id={warningId} className="text-sm">
                    This created {removedName}, so Rejecting it removes {removedName} for everyone. Its later Revisions
                    stay.
                </p>
            )}
            <AccountAlert>{failure}</AccountAlert>
            <div className="flex flex-wrap gap-2">
                <Button
                    type="submit"
                    variant="destructive"
                    disabled={busy}
                    focusableWhenDisabled
                    aria-describedby={removedName ? warningId : undefined}
                >
                    Reject
                </Button>
                <Button type="button" variant="outline" disabled={busy} focusableWhenDisabled onClick={cancel}>
                    Cancel
                </Button>
            </div>
        </Form>
    );
}

/**
 * How a field is worded on a list: what its value after the Revision is called, "Proposed" or, once Accepted, "After";
 * and the note on one changed since.
 */
type FieldWording = { after: 'Proposed' | 'After'; changedSince: string };

/**
 * One field a Revision changes: a value before, proposed (or, once Accepted, after) and now, or a list entry by entry
 * then as it is now.
 */
function FieldChange({ field, wording }: { field: ReviewField; wording: FieldWording }) {
    return (
        <section aria-label={field.field} className="grid gap-1.5">
            <h3 className={sectionHeading}>{field.field}</h3>
            {field.kind === 'value' ? (
                <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 text-sm">
                    <dt className="text-muted-foreground">Before</dt>
                    <dd>{field.before ?? 'None'}</dd>
                    <dt className="text-muted-foreground">{wording.after}</dt>
                    <dd className="font-medium">{field.proposed ?? 'None'}</dd>
                    <dt className="text-muted-foreground">Current</dt>
                    <dd>
                        {field.current ?? 'None yet'}
                        <ChangedSince field={field} note={wording.changedSince} />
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
                        <ChangedSince field={field} note={wording.changedSince} />
                    </p>
                </>
            )}
        </section>
    );
}

function ChangedSince({ field, note }: { field: ReviewField; note: string }) {
    if (!field.changedSince) return null;
    return <span className="ml-2 text-muted-foreground">{note}</span>;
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
