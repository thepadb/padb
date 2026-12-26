import { RevisionList } from '@/components/revision-list';
import { operator_revisions as revisions } from '@/generated/routes/web_reads';
import type { RevisionPage } from '@/generated/types';

export function OperatorRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return (
        <RevisionList
            page={page}
            endpoint={after => revisions.url({ operator: id }, { query: { after } })}
            leading="author"
        />
    );
}
