import { Head, Link, router } from '@inertiajs/react';
import { useRef, useState } from 'react';
import { AccountAlert } from '@/components/account-form';
import { ContributorLink } from '@/components/contributor-link';
import { ReviewStandingAction } from '@/components/review-standing-controls';
import { RevisionActionForm } from '@/components/revision-action-form';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Textarea } from '@/components/ui/textarea';
import type { ReviewProps, ReviewTab } from '@/generated/types';
import { parkUrl } from '@/lib/park';
import { reviewFieldNames, reviewFields } from '@/lib/review';
import { dayOf, savedOn } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';

const tabs = { pending: 'Pending', recent: 'Recent', rejected: 'Rejected' } satisfies Record<ReviewTab, string>;
const tabPath = (tab: ReviewTab) => (tab === 'pending' ? '/review' : `/review?tab=${tab}`);

export default function Review({ tab, revisions, next }: ReviewProps) {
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
                    {revisions.length === 0 ? (
                        <p className={quietNote}>No {tabs[tab].toLowerCase()} Revisions.</p>
                    ) : (
                        <ol aria-label={`${tabs[tab]} Revisions`} className="divide-y">
                            {revisions.map(revision => (
                                <ReviewCard key={revision.id} revision={revision} tab={tab} />
                            ))}
                        </ol>
                    )}
                    {next && (
                        <Link className={`${textLink} ${touchTarget}`} href={`/review?tab=${tab}&after=${next}`}>
                            More Revisions
                        </Link>
                    )}
                </TabsContent>
            </Tabs>
        </>
    );
}

function ReviewCard({ revision, tab }: { revision: ReviewProps['revisions'][number]; tab: ReviewTab }) {
    const [rejecting, setRejecting] = useState(false);
    const rejectButton = useRef<HTMLButtonElement>(null);
    const reasonInput = useRef<HTMLTextAreaElement>(null);
    const reasonId = `reason-${revision.id}`;
    const hydrated = useHydrated();
    // Kept once offered, so what Promote or Demote did stays said once the card no longer offers either
    const [standingOffered] = useState(revision.can_promote || revision.can_demote);
    const title = revision.record_name ?? (revision.erased ? 'Deleted Park' : 'Removed Park');
    const skipped = [...new Set([...revision.superseded_fields, ...revision.kept_fields, ...revision.skipped_now])];
    return (
        <li aria-label={title} className="grid gap-2 py-4">
            <h2 className="font-semibold break-words">
                {revision.current ? (
                    <Link className={`${textLink} ${touchTarget}`} href={parkUrl(revision.current)}>
                        {title}
                    </Link>
                ) : (
                    title
                )}
                {revision.creation && !revision.erased && <span className={`ml-2 ${quietNote}`}>New Park</span>}
            </h2>
            <p className={quietNote}>
                By <ContributorLink username={revision.author} /> ({revision.accepted} Accepted, {revision.rejected}{' '}
                Rejected)
                {revision.author_in_review && ' · In review'}
                {' · '}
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
                && reviewFields(revision.changes, revision.current).map(field => (
                    <section
                        key={field.key}
                        aria-label={reviewFieldNames[field.key]}
                        className="rounded-md border p-3 text-sm"
                    >
                        <h3 className="font-medium">{reviewFieldNames[field.key]}</h3>
                        {field.rows.map(row => (
                            <div key={row.key}>
                                {row.label && <p className="mt-2 font-medium">{row.label}</p>}
                                <dl className="grid gap-x-2 sm:grid-cols-[6rem_minmax(0,1fr)]">
                                    <dt className={quietNote}>Before</dt>
                                    <dd className="break-words">{row.before ?? 'None'}</dd>
                                    <dt className={quietNote}>{tab === 'pending' ? 'Proposed' : 'After'}</dt>
                                    <dd className="break-words">{row.proposed ?? 'None'}</dd>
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
            {hydrated && (
                <div className="flex flex-wrap gap-2">
                    {revision.can_accept && (
                        <RevisionActionForm action={`/revisions/${revision.id}/accept`}>
                            {({ processing }) => (
                                <Button type="submit" disabled={processing}>
                                    Accept
                                </Button>
                            )}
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
                        <RevisionActionForm action={`/review/${revision.id}/withdraw`}>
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
                    changes={revision.can_promote || revision.can_demote}
                />
            )}
            {rejecting && (
                <RevisionActionForm
                    label="Reject"
                    action={`/revisions/${revision.id}/reject`}
                    className="grid max-w-lg gap-2"
                >
                    {({ errors, processing }) => (
                        <>
                            <label className="grid gap-1" htmlFor={reasonId}>
                                Reason
                                <Textarea
                                    id={reasonId}
                                    ref={reasonInput}
                                    name="reason"
                                    maxLength={500}
                                    aria-invalid={!!errors.reason}
                                    aria-describedby={errors.reason ? `${reasonId}-error` : undefined}
                                />
                            </label>
                            {errors.reason && <AccountAlert id={`${reasonId}-error`}>{errors.reason}</AccountAlert>}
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
                    )}
                </RevisionActionForm>
            )}
        </li>
    );
}
