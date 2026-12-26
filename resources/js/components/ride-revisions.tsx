import { RevisionList } from '@/components/revision-list';
import { ride_revisions as revisions } from '@/generated/routes/web_reads';
import type { RevisionPage } from '@/generated/types';

export function RideRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return (
        <RevisionList
            page={page}
            endpoint={after => revisions.url({ ride: id }, { query: { after } })}
            leading="author"
        />
    );
}
