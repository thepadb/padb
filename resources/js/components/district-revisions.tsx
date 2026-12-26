import { RevisionList } from '@/components/revision-list';
import { district_revisions as revisions } from '@/generated/routes/web_reads';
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
