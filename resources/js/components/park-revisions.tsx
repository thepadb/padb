import { RevisionList } from '@/components/revision-list';
import { revisions } from '@/generated/routes/api/parks';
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
