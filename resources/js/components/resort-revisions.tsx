import { RevisionList } from '@/components/revision-list';
import { revisions } from '@/generated/routes/api/resorts';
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
