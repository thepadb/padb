// A section listing Revisions for anyone to read, newest first, with who saved each or what it saved, when, and what
// review made of it: a Park's history on its sheet, and a Contributor's Revisions on their profile. See ADR 0012 and
// docs/agents/design.md
import type { Revision } from '@padb/api-client';
import { Link } from '@tanstack/react-router';
import { cn } from 'cn';
import { CheckIcon, ClockIcon, type LucideIcon, Undo2Icon, XIcon } from 'lucide-react';
import { useRef } from 'react';
import { ContributorLink } from '@/components/contributor-link';
import { EmptyNote, Section } from '@/components/sheet';
import { quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { parkParam } from '@/lib/park';
import {
    onDay,
    revisionRecordName,
    revisionStateName,
    type ShownState,
    savedOn,
    shownState,
    supersededNote,
} from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';
import { type Page, usePages } from '@/lib/use-pages';

/**
 * Revisions from `firstPage`, with "Load more" for the rest from `fetchPage`, which moves focus to the first Revision
 * it brings. Each leads with its author, linked to their profile, in a record's history (`leading` "author"), or with
 * its record, linked to it, on a profile (`leading` "record").
 */
export function RevisionList({
    firstPage,
    fetchPage,
    leading,
    className,
}: {
    firstPage: Page<Revision> | null;
    fetchPage: (after: string | undefined) => Promise<Page<Revision> | null>;
    leading: 'author' | 'record';
    className?: string;
}) {
    const hydrated = useHydrated();
    const list = useRef<HTMLUListElement>(null);
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage,
        fetchPage,
        announce: count => `${count} more ${count === 1 ? 'Revision' : 'Revisions'} loaded.`,
        focusable: 'li',
    });
    return (
        <Section title="Revisions" className={className}>
            {items.length === 0 && !failed && <EmptyNote>No Revisions yet.</EmptyNote>}
            {items.length > 0 && (
                <ul ref={list} aria-label="Revisions" className="grid divide-y border-y">
                    {items.map(revision => (
                        <RevisionItem key={revision.id} revision={revision} leading={leading} />
                    ))}
                </ul>
            )}
            <div className="mt-4 flex items-center gap-3 text-sm empty:hidden">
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
                    {failed ? 'The Revisions could not be loaded.' : announcement}
                </p>
            </div>
        </Section>
    );
}

/** Each state's icon, beside its name, so states differ by shape and words as well as place. */
const stateIcons: Record<ShownState, LucideIcon> = {
    pending: ClockIcon,
    accepted: CheckIcon,
    rejected: XIcon,
    withdrawn: Undo2Icon,
};

/**
 * One Revision: its author or its record, when it was saved, its state, who erased it if an Admin Delete did, and any
 * reason it was Rejected and fields Superseded.
 */
function RevisionItem({ revision, leading }: { revision: Revision; leading: 'author' | 'record' }) {
    const state = shownState(revision);
    const Icon = stateIcons[state];
    const superseded = supersededNote(revision.superseded_fields);
    return (
        // Focusable from script only, so "Load more" can move focus to it
        <li tabIndex={-1} className="grid gap-1 py-3 outline-none focus-visible:ring-2 focus-visible:ring-ring">
            <div className="flex flex-wrap items-baseline justify-between gap-x-4">
                {leading === 'author' ? (
                    <p className="font-medium break-words">
                        {/* Stands on its own line rather than within a sentence, so a 44px touch target */}
                        By <ContributorLink username={revision.author} className={touchTarget} />
                    </p>
                ) : (
                    <p className="font-medium break-words">
                        {/* The sheet answers for a removed or deleted Park too, saying when it went */}
                        <Link
                            to="/parks/$park"
                            params={{ park: parkParam({ id: revision.record.id, name: revision.record.name ?? '' }) }}
                            className={cn(textLink, touchTarget)}
                        >
                            {revisionRecordName(revision)}
                        </Link>
                    </p>
                )}
                <p className={cn('inline-flex items-center gap-1.5 text-sm', state === 'pending' && 'italic')}>
                    <Icon aria-hidden="true" className="size-3.5 shrink-0 self-center" />
                    {revisionStateName(state)}
                </p>
            </div>
            <p className={quietNote}>
                <time dateTime={revision.created_at}>{savedOn(revision.created_at)}</time>
            </p>
            {revision.erased_at && revision.erased_by && (
                <p className="text-sm">
                    Deleted by <ContributorLink username={revision.erased_by} /> {onDay(revision.erased_at)}
                </p>
            )}
            {revision.rejected_reason && <p className="text-sm">Reason: {revision.rejected_reason}</p>}
            {superseded && <p className={quietNote}>{superseded}</p>}
        </li>
    );
}
