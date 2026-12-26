import { RevisionList } from '@/components/revision-list';
import { ride_model_revisions as revisions } from '@/generated/routes/web_reads';
import type { RevisionPage } from '@/generated/types';

export function RideModelRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return (
        <RevisionList
            page={page}
            endpoint={after => revisions.url({ ride_model: id }, { query: { after } })}
            leading="author"
        />
    );
}
