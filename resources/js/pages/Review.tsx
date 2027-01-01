import { Field as FieldPrimitive } from '@base-ui/react/field';
import { Head, Link, router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';
import { AccountStatus } from '@/components/account-form';
import { ContributorLink } from '@/components/contributor-link';
import { ReviewStandingAction } from '@/components/review-standing-controls';
import { RevisionActionForm } from '@/components/revision-action-form';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Textarea } from '@/components/ui/textarea';
import { accept, reject, show, withdraw } from '@/generated/routes/review';
import type { ReviewProps, ReviewTab } from '@/generated/types';
import { MAX_REASON_LENGTH, recordReviews, withRejected } from '@/lib/review';
import { dayOf, savedOn } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';

const tabs = { pending: 'Pending', recent: 'Recent', rejected: 'Rejected' } satisfies Record<ReviewTab, string>;
const tabPath = (tab: ReviewTab, after?: string) =>
    show.url({ query: { tab: tab === 'pending' && !after ? undefined : tab, after } });

type Revision = ReviewProps['revisions'][number];

export default function Review({ tab, revisions, next }: ReviewProps) {
    // Rejected from Recent, kept until the tab changes so the card still offers Demote, as a bad edit is often why
    const [rejected, setRejected] = useState<Array<{ revision: Revision; reason: string }>>([]);
    // The card just Rejected, focused once it's back, as its Reject form has gone
    const [focused, setFocused] = useState<string | null>(null);
    const shown =
        tab === 'recent'
            ? withRejected(
                  revisions,
                  rejected.map(({ revision }) => revision),
              )
            : revisions;
    return (
        <>
            <Head title="Review" />
            <h1 className={`${pageHeading} mb-4`}>Review</h1>
            <Tabs
                value={tab}
                onValueChange={(next: ReviewTab) => router.get(tabPath(next), {}, { preserveScroll: true })}
            >
                <TabsList aria-label="Review">
                    {Object.entries(tabs).map(([value, label]) => (
                        <TabsTrigger key={value} value={value}>
                            {label}
                        </TabsTrigger>
                    ))}
                </TabsList>
                <TabsContent value={tab}>
                    {shown.length === 0 ? (
                        <p className={quietNote}>No {tabs[tab].toLowerCase()} Revisions.</p>
                    ) : (
                        <ol aria-label={`${tabs[tab]} Revisions`} className="divide-y">
                            {shown.map(revision => (
                                <ReviewCard
                                    key={revision.id}
                                    revision={revision}
                                    tab={tab}
                                    rejectedReason={rejected.find(kept => kept.revision.id === revision.id)?.reason}
                                    onRejected={reason => {
                                        setRejected(kept => [...kept, { revision, reason }]);
                                        setFocused(revision.id);
                                    }}
                                    focus={focused === revision.id}
                                    onFocused={() => setFocused(null)}
                                />
                            ))}
                        </ol>
                    )}
                    {next && (
                        <Link className={`${textLink} ${touchTarget}`} href={tabPath(tab, next)}>
                            More Revisions
                        </Link>
                    )}
                </TabsContent>
            </Tabs>
        </>
    );
}

function ReviewCard({
    revision,
    tab,
    rejectedReason,
    onRejected,
    focus,
    onFocused,
}: {
    revision: Revision;
    tab: ReviewTab;
    /** Set once Rejected from Recent, where the card stays */
    rejectedReason?: string;
    onRejected: (reason: string) => void;
    focus: boolean;
    onFocused: () => void;
}) {
    const [rejecting, setRejecting] = useState(false);
    const item = useRef<HTMLLIElement>(null);
    useEffect(() => {
        if (!focus) return;
        item.current?.focus();
        onFocused();
    }, [focus, onFocused]);
    const rejectButton = useRef<HTMLButtonElement>(null);
    const reasonInput = useRef<HTMLTextAreaElement>(null);
    const hydrated = useHydrated();
    // Kept once offered, so what Promote or Demote did stays said once the card no longer offers either
    const [standingOffered] = useState(revision.can_promote || revision.can_demote);
    // Set once Promote or Demote is done, as a card kept once Rejected still has the flags it was loaded with
    const [standingChanged, setStandingChanged] = useState(false);
    const record = recordReviews[revision.record_type];
    const currentUrl = record.url(revision.current);
    const title = revision.record_name ?? `${revision.erased ? 'Deleted' : 'Removed'} ${record.label}`;
    const skipped = [...new Set([...revision.superseded_fields, ...revision.kept_fields, ...revision.skipped_now])];
    return (
        // Focusable from script only, so focus has somewhere to go once Reject goes
        <li ref={item} tabIndex={-1} aria-label={title} className="grid gap-2 py-4 outline-none">
            <h2 className="font-semibold break-words">
                {currentUrl ? (
                    <Link className={`${textLink} ${touchTarget}`} href={currentUrl}>
                        {title}
                    </Link>
                ) : (
                    title
                )}
                {revision.creation && !revision.erased && (
                    <span className={`ml-2 ${quietNote}`}>New {record.label}</span>
                )}
            </h2>
            <p className={quietNote}>
                By <ContributorLink username={revision.author} /> ({revision.accepted} Accepted, {revision.rejected}{' '}
                Rejected)
                {revision.author_in_review && ' · In review'}
                {' · '}
                {!revision.creation && `${record.label} · `}
                <time dateTime={revision.created_at}>{savedOn(revision.created_at)}</time>
            </p>
            {revision.erased && <p>Deleted by an Admin</p>}
            {revision.accepted_at && tab !== 'pending' && (
                <p className={quietNote}>
                    Accepted <time dateTime={revision.accepted_at}>{dayOf(revision.accepted_at)}</time>
                </p>
            )}
            {revision.rejected_at && (
                <p className={quietNote}>
                    Rejected
                    {revision.rejected_by && (
                        <>
                            {' '}
                            by <ContributorLink username={revision.rejected_by} />
                        </>
                    )}
                    {' on '}
                    <time dateTime={revision.rejected_at}>{dayOf(revision.rejected_at)}</time>
                </p>
            )}
            {revision.rejected_reason && <p>Reason: {revision.rejected_reason}</p>}
            {!revision.erased
                && record.fields(revision.changes, revision.current).map(field => (
                    <section
                        key={field.key}
                        aria-label={record.fieldNames[field.key]}
                        className="rounded-md border p-3 text-sm"
                    >
                        <h3 className="font-medium">{record.fieldNames[field.key]}</h3>
                        {field.rows.map(row => (
                            <div key={row.key}>
                                {row.label && <p className="mt-2 font-medium">{row.label}</p>}
                                <dl className="grid gap-x-2 sm:grid-cols-[6rem_minmax(0,1fr)]">
                                    <dt className={quietNote}>Before</dt>
                                    <dd className="break-words">{row.before ?? 'None'}</dd>
                                    <dt className={quietNote}>{tab === 'pending' ? 'Proposed' : 'After'}</dt>
                                    <dd className="break-words">{row.proposed ?? 'None'}</dd>
                                    {/* Areas are judged one by one. See ADR 0012 */}
                                    {skipped.includes(`${field.key}.${row.key}`) && (
                                        <>
                                            <dt className={quietNote}>Now</dt>
                                            <dd className="break-words">{row.current ?? 'None'} (changed since)</dd>
                                        </>
                                    )}
                                </dl>
                            </div>
                        ))}
                        <dl className="grid gap-x-2 sm:grid-cols-[6rem_minmax(0,1fr)]">
                            <dt className={quietNote}>Current</dt>
                            <dd className="break-words">
                                {field.current || 'None'}
                                {skipped.includes(field.key) && ' (changed since)'}
                            </dd>
                        </dl>
                    </section>
                ))}
            <AccountStatus>
                {rejectedReason !== undefined && 'Rejected.'}
                {/* In the status, so it's announced with it */}
                {rejectedReason && <span className="block"> Reason: {rejectedReason}</span>}
            </AccountStatus>
            {hydrated && rejectedReason === undefined && (
                <div className="flex flex-wrap gap-2">
                    {revision.can_accept && (
                        <RevisionActionForm
                            action={accept.url({ revision: revision.id })}
                            className="grid gap-2"
                            preserveState
                        >
                            {({ errors, processing }) => {
                                const revisionError =
                                    errors.revision
                                    ?? errors.areas
                                    ?? errors.manufacturer
                                    ?? errors.ride_model
                                    ?? errors.relocated_from;
                                return (
                                    <>
                                        {revisionError && (
                                            <p role="alert" className="text-sm text-destructive">
                                                {revisionError}
                                            </p>
                                        )}
                                        <Button type="submit" disabled={processing} className="w-fit">
                                            Accept
                                        </Button>
                                    </>
                                );
                            }}
                        </RevisionActionForm>
                    )}
                    {revision.can_reject && !rejecting && (
                        <Button
                            ref={rejectButton}
                            variant="outline"
                            onClick={() => {
                                setRejecting(true);
                                requestAnimationFrame(() => reasonInput.current?.focus());
                            }}
                        >
                            Reject
                        </Button>
                    )}
                    {revision.can_withdraw && (
                        <RevisionActionForm
                            action={withdraw.url({ revision: revision.id }, { query: { from: 'review' } })}
                        >
                            {({ processing }) => (
                                <Button type="submit" variant="outline" disabled={processing}>
                                    Withdraw
                                </Button>
                            )}
                        </RevisionActionForm>
                    )}
                </div>
            )}
            {standingOffered && (
                <ReviewStandingAction
                    username={revision.author}
                    inReview={revision.can_promote}
                    changes={!standingChanged && (revision.can_promote || revision.can_demote)}
                    onChanged={() => setStandingChanged(true)}
                />
            )}
            {rejecting && (
                <RevisionActionForm
                    label="Reject"
                    action={reject.url({ revision: revision.id })}
                    className="grid max-w-lg gap-2"
                    preserveState={tab === 'recent'}
                    onDone={data => {
                        if (tab !== 'recent') return;
                        setRejecting(false);
                        onRejected(String(data.reason ?? '').trim());
                    }}
                >
                    {({ errors, processing }) => {
                        const revisionError = errors.revision ?? errors.areas ?? errors.ride_model;
                        return (
                            <>
                                {revisionError && (
                                    <p role="alert" className="text-sm text-destructive">
                                        {revisionError}
                                    </p>
                                )}
                                <Field name="reason">
                                    <FieldLabel>Reason</FieldLabel>
                                    {/* Base UI's control, so the Field labels it and links its error */}
                                    <FieldPrimitive.Control
                                        render={<Textarea ref={reasonInput} />}
                                        name="reason"
                                        maxLength={MAX_REASON_LENGTH}
                                    />
                                    <FieldError />
                                </Field>
                                <div className="flex gap-2">
                                    <Button type="submit" variant="destructive" disabled={processing}>
                                        Reject
                                    </Button>
                                    <Button
                                        type="button"
                                        variant="outline"
                                        onClick={() => {
                                            setRejecting(false);
                                            requestAnimationFrame(() => rejectButton.current?.focus());
                                        }}
                                    >
                                        Cancel
                                    </Button>
                                </div>
                            </>
                        );
                    }}
                </RevisionActionForm>
            )}
        </li>
    );
}
