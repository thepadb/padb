import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { useRef } from 'react';
import { ContributorLink } from '@/components/contributor-link';
import { EmptyNote } from '@/components/sheet';
import { quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import type { RevisionPage, RevisionResource } from '@/generated/types';
import { parkUrl } from '@/lib/park';
import { savedOn } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';
import { usePages } from '@/lib/use-pages';

export function RevisionList({
    page,
    endpoint,
    leading,
}: {
    page: RevisionPage;
    endpoint: string;
    leading: 'author' | 'record';
}) {
    const hydrated = useHydrated();
    const list = useRef<HTMLOListElement>(null);
    const { items, hasMore, loading, failed, announcement, load } = usePages({
        firstPage: { items: page.revisions, next: page.next },
        async fetchPage(after) {
            const query = after ? new URLSearchParams({ after }) : '';
            const response = await fetch(`${endpoint}?${query}`);
            if (!response.ok) return null;
            const more: RevisionPage = await response.json();
            return { items: more.revisions, next: more.next };
        },
        announce: count => `${count} more ${count === 1 ? 'Revision' : 'Revisions'} loaded.`,
        focusable: 'li',
    });
    if (items.length === 0) return <EmptyNote>No Revisions yet.</EmptyNote>;
    return (
        <>
            <ol ref={list} aria-label="Revisions" className="divide-y text-sm">
                {items.map(revision => (
                    <RevisionItem key={revision.id} revision={revision} leading={leading} />
                ))}
            </ol>
            {hydrated && hasMore && (
                <Button variant="outline" disabled={loading} focusableWhenDisabled onClick={() => load(list.current)}>
                    {failed ? 'Try again' : 'Load more'}
                </Button>
            )}
            <p role="status" className={failed ? 'text-sm text-destructive' : 'sr-only'}>
                {failed ? 'The Revisions could not be loaded.' : announcement}
            </p>
        </>
    );
}

function RevisionItem({ revision, leading }: { revision: RevisionResource; leading: 'author' | 'record' }) {
    const { record } = revision;
    return (
        <li tabIndex={-1} className="py-2 outline-none focus-visible:ring-2 focus-visible:ring-ring">
            <p className="font-medium break-words">
                {leading === 'author' ? (
                    <ContributorLink username={revision.author} className={touchTarget} />
                ) : (
                    <Link
                        href={parkUrl({ id: record.id, name: record.name ?? '' })}
                        className={cn(textLink, touchTarget)}
                    >
                        {record.name ?? 'Park'}
                    </Link>
                )}
            </p>
            <p className={quietNote}>
                <time dateTime={revision.created_at}>{savedOn(revision.created_at)}</time>
                {' · '}
                <span className="capitalize">{revision.state}</span>
            </p>
            {revision.rejected_reason && <p>{revision.rejected_reason}</p>}
        </li>
    );
}
