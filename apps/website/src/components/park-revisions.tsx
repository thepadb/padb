// The Revisions section of a Park's sheet: every save of it, newest first, for anyone to read, with who saved it,
// when, and what review made of it. See ADR 0012 and docs/agents/design.md
import type { Revision } from '@padb/api-client';
import { cn } from 'cn';
import { CheckIcon, ClockIcon, type LucideIcon, Undo2Icon, XIcon } from 'lucide-react';
import { useRef } from 'react';
import { EmptyNote, Section } from '@/components/sheet';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { getParkRevisions } from '@/lib/park-revisions';
import { authoredBy, revisionStateName, type ShownState, savedOn, shownState, supersededNote } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';
import { type Page, usePages } from '@/lib/use-pages';

/**
 * The Park `id`'s Revisions from `firstPage`, with "Load more" for the rest, which moves focus to the first Revision
 * it brings.
 */
export function ParkRevisions({
    id,
    firstPage,
    className,
}: {
    id: string;
    firstPage: Page<Revision> | null;
    className?: string;
}) {
    const hydrated = useHydrated();
    const list = useRef<HTMLUListElement>(null);
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage,
        fetchPage: after => getParkRevisions({ data: { id, after } }),
        announce: count => `${count} more ${count === 1 ? 'Revision' : 'Revisions'} loaded.`,
        focusable: 'li',
    });
    return (
        <Section title="Revisions" className={className}>
            {items.length === 0 && !failed && <EmptyNote>No Revisions yet.</EmptyNote>}
            {items.length > 0 && (
                <ul ref={list} aria-label="Revisions" className="grid divide-y border-y">
                    {items.map(revision => (
                        <ParkRevision key={revision.id} revision={revision} />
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

/** One Revision: who saved it and when, its state, and any reason it was Rejected and fields Superseded. */
function ParkRevision({ revision }: { revision: Revision }) {
    const state = shownState(revision);
    const Icon = stateIcons[state];
    const superseded = supersededNote(revision.superseded_fields);
    return (
        // Focusable from script only, so "Load more" can move focus to it
        <li tabIndex={-1} className="grid gap-1 py-3 outline-none focus-visible:ring-2 focus-visible:ring-ring">
            <div className="flex flex-wrap items-baseline justify-between gap-x-4">
                <p className="font-medium break-words">{authoredBy(revision.author)}</p>
                <p className={cn('inline-flex items-center gap-1.5 text-sm', state === 'pending' && 'italic')}>
                    <Icon aria-hidden="true" className="size-3.5 shrink-0 self-center" />
                    {revisionStateName(state)}
                </p>
            </div>
            <p className={quietNote}>
                <time dateTime={revision.created_at}>{savedOn(revision.created_at)}</time>
            </p>
            {revision.rejected_reason && <p className="text-sm">Reason: {revision.rejected_reason}</p>}
            {superseded && <p className={quietNote}>{superseded}</p>}
        </li>
    );
}
