import { RevisionList } from '@/components/revision-list';
import { revisions } from '@/generated/routes/api/shows';
import type { RevisionPage } from '@/generated/types';

export function ShowRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return (
        <RevisionList
            page={page}
            endpoint={after => revisions.url({ show: id }, { query: { after } })}
            leading="author"
        />
    );
}
