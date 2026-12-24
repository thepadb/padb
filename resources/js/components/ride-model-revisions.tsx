import { RevisionList } from '@/components/revision-list';
import { revisions } from '@/generated/routes/api/ride_models';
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
