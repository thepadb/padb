import { RevisionList } from '@/components/revision-list';
import { park_revisions as revisions } from '@/generated/routes/web_reads';
import type { RevisionPage } from '@/generated/types';

export function ParkRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return (
        <RevisionList
            page={page}
            endpoint={after => revisions.url({ park: id }, { query: { after } })}
            leading="author"
        />
    );
}
