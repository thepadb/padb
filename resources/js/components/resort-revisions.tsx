import { RevisionList } from '@/components/revision-list';
import { resort_revisions as revisions } from '@/generated/routes/web_reads';
import type { RevisionPage } from '@/generated/types';

export function ResortRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return (
        <RevisionList
            page={page}
            endpoint={after => revisions.url({ resort: id }, { query: { after } })}
            leading="author"
        />
    );
}
