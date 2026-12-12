import { useState } from 'react';
import { EmptyNote } from '@/components/sheet';
import { Button } from '@/components/ui/button';
import type { RevisionPage, RevisionResource } from '@/generated/types';
import { savedOn } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';

export function ParkRevisions({ id, page }: { id: string; page: RevisionPage }) {
    const hydrated = useHydrated();
    const [older, setOlder] = useState<Array<RevisionResource>>([]);
    const [next, setNext] = useState(page.next);
    const [loading, setLoading] = useState(false);
    const [failed, setFailed] = useState(false);
    const loadMore = async () => {
        if (!next || loading) return;
        setLoading(true);
        setFailed(false);
        try {
            const response = await fetch(`/api/v1/parks/${id}/revisions?${new URLSearchParams({ after: next })}`);
            if (!response.ok) throw new Error('Could not load Revisions');
            const more: RevisionPage = await response.json();
            setOlder(prior => [...prior, ...more.revisions]);
            setNext(more.next);
        } catch {
            setFailed(true);
        } finally {
            setLoading(false);
        }
    };
    if (page.revisions.length === 0) return <EmptyNote>No Revisions yet.</EmptyNote>;
    return (
        <>
            <ol className="divide-y text-sm">
                {[...page.revisions, ...older].map(revision => (
                    <li key={revision.id} className="py-2">
                        <p className="font-medium">{revision.author}</p>
                        <p className="text-muted-foreground">
                            <time dateTime={revision.created_at}>{savedOn(revision.created_at)}</time>
                            {' · '}
                            <span className="capitalize">{revision.state}</span>
                        </p>
                        {revision.rejected_reason && <p>{revision.rejected_reason}</p>}
                    </li>
                ))}
            </ol>
            {failed && <p role="alert">Could not load Revisions.</p>}
            {hydrated && next && (
                <Button variant="outline" onClick={loadMore} disabled={loading}>
                    {failed ? 'Try again' : 'Load more'}
                </Button>
            )}
        </>
    );
}
