import { RevisionList } from '@/components/revision-list';
import { revisions } from '@/generated/routes/api/districts';
import type { RevisionPage } from '@/generated/types';

export function DistrictRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return (
        <RevisionList
            page={page}
            endpoint={after => revisions.url({ district: id }, { query: { after } })}
            leading="author"
        />
    );
}
